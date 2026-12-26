(function () {
  "use strict";

  const THEMES = ["auto", "light", "dark"];
  const THEME_LABELS = {
    auto: { icon: "🔄", text: "自动" },
    light: { icon: "☀️", text: "浅色" },
    dark: { icon: "🌙", text: "深色" },
  };
  const PALETTES = ["warm", "jade", "sakura", "sea"];
  const PALETTE_LABELS = {
    warm: "暖阳",
    jade: "青瓷",
    sakura: "樱霞",
    sea: "海盐",
  };

  const $ = (id) => document.getElementById(id);
  const currentDateEl = $("currentDate");
  const currentTimeEl = $("currentTime");
  const currentLunarEl = $("currentLunar");
  const dailyQuoteEl = $("dailyQuote");
  const settingsToggleEl = $("settingsToggle");
  const settingsPanelEl = $("settingsPanel");
  const themeToggleEl = $("themeToggle");
  const paletteToggleEl = $("paletteToggle");
  const autoLaunchToggleEl = $("autoLaunchToggle");
  const prevMonthEl = $("prevMonth");
  const nextMonthEl = $("nextMonth");
  const todayBtnEl = $("todayBtn");
  const navTitleEl = $("navTitle");
  const calendarGridEl = $("calendarGrid");
  const daysToSpringEl = $("daysToSpring");
  const quitBtnEl = $("quitBtn");
  const weekdaysEl = $("weekdays");
  const trayStyleToggleEl = $("trayStyleToggle");
  const weekStartToggleEl = $("weekStartToggle");

  const state = {
    theme: "auto",
    palette: "warm",
    settings: { tray_style: "full", week_start: "monday" },
    viewYear: new Date().getFullYear(),
    viewMonth: new Date().getMonth(),
    lastDateKey: "",
    renderSeq: 0,
    trayPending: false,
    weekPending: false,
  };

  function invoke(command, args) {
    return window.__TAURI__.core.invoke(command, args);
  }

  function pad2(value) {
    return String(value).padStart(2, "0");
  }

  function readTheme() {
    let stored = null;
    try {
      stored = window.localStorage.getItem("theme");
    } catch (error) {
      console.error("读取主题设置失败:", error);
    }
    return THEMES.includes(stored) ? stored : "auto";
  }

  function saveTheme(theme) {
    try {
      window.localStorage.setItem("theme", theme);
    } catch (error) {
      console.error("保存主题设置失败:", error);
    }
  }

  function applyTheme() {
    document.body.classList.remove("dark-mode", "light-mode");
    if (state.theme !== "auto") {
      document.body.classList.add(`${state.theme}-mode`);
    }

    const labels = THEME_LABELS[state.theme] || THEME_LABELS.auto;
    const icon = themeToggleEl.querySelector(".theme-icon");
    const text = themeToggleEl.querySelector(".theme-text");
    if (icon) icon.textContent = labels.icon;
    if (text) text.textContent = labels.text;
  }

  function readPalette() {
    let stored = null;
    try {
      stored = window.localStorage.getItem("palette");
    } catch (error) {
      console.error("读取配色设置失败:", error);
    }
    return PALETTES.includes(stored) ? stored : "warm";
  }

  function savePalette(palette) {
    try {
      window.localStorage.setItem("palette", palette);
    } catch (error) {
      console.error("保存配色设置失败:", error);
    }
  }

  function applyPalette() {
    document.body.dataset.palette = state.palette;
    const label = PALETTE_LABELS[state.palette] || PALETTE_LABELS.warm;
    const text = paletteToggleEl.querySelector(".theme-text");
    if (text) text.textContent = label;
    paletteToggleEl.setAttribute("aria-label", `切换配色，当前：${label}`);
  }

  function applySettings(settings) {
    if (!settings || typeof settings !== "object") return;
    state.settings = {
      tray_style: settings.tray_style === "compact" ? "compact" : "full",
      week_start: settings.week_start === "sunday" ? "sunday" : "monday",
    };

    const compact = state.settings.tray_style === "compact";
    const trayIcon = trayStyleToggleEl.querySelector(".theme-icon");
    const trayText = trayStyleToggleEl.querySelector(".theme-text");
    if (trayIcon) trayIcon.textContent = compact ? "📅" : "🐱";
    if (trayText) trayText.textContent = compact ? "小图标" : "猫 + 时间";

    const weekText = weekStartToggleEl.querySelector(".theme-text");
    if (weekText) {
      weekText.textContent = state.settings.week_start === "sunday" ? "周日" : "周一";
    }
  }

  function renderWeekdays() {
    const names =
      state.settings.week_start === "sunday"
        ? ["日", "一", "二", "三", "四", "五", "六"]
        : ["一", "二", "三", "四", "五", "六", "日"];

    const fragment = document.createDocumentFragment();
    names.forEach((name, index) => {
      const span = document.createElement("span");
      span.className = "weekday";
      const isWeekend =
        state.settings.week_start === "sunday" ? index === 0 || index === 6 : index >= 5;
      if (isWeekend) span.classList.add("is-weekend");
      span.textContent = name;
      fragment.appendChild(span);
    });
    weekdaysEl.replaceChildren(fragment);
  }

  function createDayCell(cell) {
    const cellEl = document.createElement("div");
    const classes = ["day-cell"];
    if (cell.other_month) classes.push("other-month");
    if (cell.today) classes.push("today");
    if (cell.weekend) classes.push("weekend");
    if (cell.holiday) {
      classes.push(cell.holiday.kind === "legal" ? "holiday" : cell.holiday.kind);
    }
    cellEl.className = classes.join(" ");
    cellEl.dataset.day = String(cell.day);
    cellEl.setAttribute("role", "gridcell");
    if (cell.today) cellEl.setAttribute("aria-current", "date");

    if (cell.holiday) {
      if (cell.holiday.kind === "legal") {
        const badge = document.createElement("span");
        badge.className = "day-badge day-badge-holiday";
        badge.textContent = "休";
        cellEl.appendChild(badge);
      } else if (cell.holiday.kind === "workday") {
        const badge = document.createElement("span");
        badge.className = "day-badge day-badge-workday";
        badge.textContent = "班";
        cellEl.appendChild(badge);
      }
    }

    const numberEl = document.createElement("span");
    numberEl.className = "day-number";
    numberEl.textContent = String(cell.day);
    cellEl.appendChild(numberEl);

    const textEl = document.createElement("span");
    if (cell.holiday && cell.holiday.name) {
      textEl.className = "day-holiday-name";
      textEl.textContent = cell.holiday.name;
    } else if (cell.solar_term) {
      textEl.className = "day-lunar day-solar-term";
      textEl.textContent = cell.solar_term;
    } else {
      textEl.className = "day-lunar";
      textEl.textContent = cell.lunar_text || "";
    }
    cellEl.appendChild(textEl);

    return cellEl;
  }

  async function renderCalendar() {
    const seq = ++state.renderSeq;
    const year = state.viewYear;
    const month = state.viewMonth;

    try {
      const view = await invoke("get_month", { year, month: month + 1 });
      if (seq !== state.renderSeq) return;

      navTitleEl.textContent = view.title;
      const fragment = document.createDocumentFragment();
      view.cells.forEach((cell) => fragment.appendChild(createDayCell(cell)));
      calendarGridEl.replaceChildren(fragment);
      calendarGridEl.setAttribute("aria-label", view.title);
    } catch (error) {
      // 旧请求即使失败也不能覆盖当前已显示的内容。
      if (seq === state.renderSeq) {
        console.error("加载月历失败:", error);
      }
    }
  }

  function stepMonth(delta) {
    const next = new Date(state.viewYear, state.viewMonth + delta, 1);
    if (next.getFullYear() < 1901 || next.getFullYear() > 2099) return;
    state.viewYear = next.getFullYear();
    state.viewMonth = next.getMonth();
    renderCalendar();
  }

  async function loadTodayInfo() {
    try {
      const info = await invoke("get_today_info");
      currentLunarEl.textContent = info.lunar_text;
      const days = info.spring_days;
      if (days === null || days === undefined) {
        daysToSpringEl.textContent = "已过";
        daysToSpringEl.classList.remove("is-today");
      } else if (days === 0) {
        daysToSpringEl.textContent = "今天";
        daysToSpringEl.classList.add("is-today");
      } else {
        daysToSpringEl.textContent = `${days}天`;
        daysToSpringEl.classList.remove("is-today");
      }
    } catch (error) {
      console.error("加载今日信息失败:", error);
    }
  }

  async function loadQuote() {
    try {
      const quote = await invoke("get_quote");
      if (typeof quote === "string" && quote.length > 0) {
        dailyQuoteEl.textContent = quote;
      }
    } catch (error) {
      console.error("加载每日一句失败:", error);
    }
  }

  async function loadAutoLaunch() {
    try {
      const enabled = await invoke("get_auto_launch");
      autoLaunchToggleEl.checked = Boolean(enabled);
    } catch (error) {
      console.error("读取开机启动状态失败:", error);
    }
  }

  function updateClock() {
    const now = new Date();
    currentDateEl.textContent = `${now.getFullYear()}年${pad2(now.getMonth() + 1)}月${pad2(now.getDate())}日`;
    currentTimeEl.textContent = `${pad2(now.getHours())}:${pad2(now.getMinutes())}:${pad2(now.getSeconds())}`;

    const key = `${now.getFullYear()}-${now.getMonth()}-${now.getDate()}`;
    const dateChanged = state.lastDateKey !== "" && state.lastDateKey !== key;
    state.lastDateKey = key;

    if (dateChanged) {
      loadTodayInfo();
      if (
        state.viewYear === now.getFullYear() &&
        state.viewMonth === now.getMonth()
      ) {
        renderCalendar();
      }
    }
  }

  function setSettingsOpen(open) {
    settingsPanelEl.classList.toggle("show", open);
    settingsToggleEl.classList.toggle("active", open);
    settingsToggleEl.setAttribute("aria-expanded", String(open));
    settingsPanelEl.setAttribute("aria-hidden", String(!open));
    if (open) {
      settingsPanelEl.removeAttribute("inert");
    } else {
      settingsPanelEl.setAttribute("inert", "");
    }
  }

  function bindFocusModality() {
    document.addEventListener(
      "pointerdown",
      () => document.body.classList.remove("keyboard-nav"),
      true
    );
    document.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Tab") {
          document.body.classList.add("keyboard-nav");
        }
      },
      true
    );
    window.addEventListener("blur", () => {
      document.body.classList.remove("keyboard-nav");
      if (document.activeElement instanceof HTMLElement) {
        document.activeElement.blur();
      }
    });
  }

  function bindEvents() {
    themeToggleEl.addEventListener("click", () => {
      const index = THEMES.indexOf(state.theme);
      state.theme = THEMES[(index + 1) % THEMES.length];
      saveTheme(state.theme);
      applyTheme();
    });

    paletteToggleEl.addEventListener("click", () => {
      const index = PALETTES.indexOf(state.palette);
      state.palette = PALETTES[(index + 1) % PALETTES.length];
      savePalette(state.palette);
      applyPalette();
    });

    trayStyleToggleEl.addEventListener("click", async () => {
      if (state.trayPending) return;
      state.trayPending = true;
      trayStyleToggleEl.disabled = true;
      const next = state.settings.tray_style === "full" ? "compact" : "full";
      try {
        const updated = await invoke("set_tray_style", { style: next });
        applySettings(updated);
      } catch (error) {
        console.error("切换状态栏样式失败:", error);
      } finally {
        state.trayPending = false;
        trayStyleToggleEl.disabled = false;
      }
    });

    weekStartToggleEl.addEventListener("click", async () => {
      if (state.weekPending) return;
      state.weekPending = true;
      weekStartToggleEl.disabled = true;
      const next = state.settings.week_start === "monday" ? "sunday" : "monday";
      try {
        const updated = await invoke("set_week_start", { weekStart: next });
        applySettings(updated);
        renderWeekdays();
        renderCalendar();
      } catch (error) {
        console.error("切换每周起始日失败:", error);
      } finally {
        state.weekPending = false;
        weekStartToggleEl.disabled = false;
      }
    });

    autoLaunchToggleEl.addEventListener("change", async () => {
      const desired = autoLaunchToggleEl.checked;
      autoLaunchToggleEl.disabled = true;
      try {
        const actual = await invoke("set_auto_launch", { enabled: desired });
        autoLaunchToggleEl.checked = Boolean(actual);
      } catch (error) {
        console.error("切换开机启动失败:", error);
        autoLaunchToggleEl.checked = !desired;
      } finally {
        autoLaunchToggleEl.disabled = false;
      }
    });

    settingsToggleEl.addEventListener("click", () => {
      setSettingsOpen(!settingsPanelEl.classList.contains("show"));
    });

    prevMonthEl.addEventListener("click", () => stepMonth(-1));
    nextMonthEl.addEventListener("click", () => stepMonth(1));
    todayBtnEl.addEventListener("click", () => {
      const now = new Date();
      state.viewYear = now.getFullYear();
      state.viewMonth = now.getMonth();
      renderCalendar();
    });

    quitBtnEl.addEventListener("click", async () => {
      try {
        await invoke("quit_app");
      } catch (error) {
        console.error("退出应用失败:", error);
      }
    });

    document.addEventListener("dragover", (event) => event.preventDefault());
    document.addEventListener("drop", (event) => event.preventDefault());
  }

  async function init() {
    state.theme = readTheme();
    applyTheme();
    state.palette = readPalette();
    applyPalette();
    updateClock();
    bindEvents();
    bindFocusModality();

    // 开机启动状态与月历渲染互不依赖，可以并行读取。
    loadAutoLaunch();

    // 必须先读取设置，再渲染周标题和月历，避免默认周一先闪一下。
    try {
      const settings = await invoke("get_settings");
      applySettings(settings);
    } catch (error) {
      console.error("读取设置失败:", error);
      applySettings(state.settings);
    }

    renderWeekdays();
    await renderCalendar();
    loadTodayInfo();
    loadQuote();

    window.setInterval(updateClock, 1000);
    window.setInterval(loadQuote, 60000);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init, { once: true });
  } else {
    init();
  }
})();
