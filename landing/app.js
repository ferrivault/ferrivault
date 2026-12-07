/**
 * FerriVault Landing Page — Pure Vanilla ES6 JavaScript
 * Zero external runtime dependencies.
 */

const DEMO_THEMES = {
  "ferrivault-dark": {
    accent: "#175ddc",
    accentHover: "#3b82f6",
    accentLight: "#60a5fa",
    appBg: "#020617",
    panelBg: "#0f172a",
    cardBg: "#1e293b",
    border: "#334155",
    text: "#f1f5f9",
    textSec: "#94a3b8",
    textMuted: "#64748b",
  },
  "ferri-iron": {
    accent: "#476685",
    accentHover: "#5b7fa3",
    accentLight: "#8eb0cf",
    appBg: "#121417",
    panelBg: "#1b1f24",
    cardBg: "#262b32",
    border: "#3b424c",
    text: "#f0f3f6",
    textSec: "#a8b2bd",
    textMuted: "#6e7782",
  },
  "rust-oxide": {
    accent: "#b7410e",
    accentHover: "#d9531e",
    accentLight: "#f07b42",
    appBg: "#140c09",
    panelBg: "#1f130e",
    cardBg: "#2d1c15",
    border: "#4a2e22",
    text: "#faf2ed",
    textSec: "#d6b8a8",
    textMuted: "#947262",
  },
  "emerald-vault": {
    accent: "#059669",
    accentHover: "#10b981",
    accentLight: "#34d399",
    appBg: "#02100c",
    panelBg: "#061c15",
    cardBg: "#0d2b22",
    border: "#164436",
    text: "#ecfdf5",
    textSec: "#86efac",
    textMuted: "#4b856d",
  },
  "catppuccin-mocha": {
    accent: "#7c3aed",
    accentHover: "#8b5cf6",
    accentLight: "#c4b5fd",
    appBg: "#11111b",
    panelBg: "#181825",
    cardBg: "#1e1e2e",
    border: "#313244",
    text: "#cdd6f4",
    textSec: "#a6adc8",
    textMuted: "#6c7086",
  },
  "nordic-frost": {
    accent: "#5e81ac",
    accentHover: "#81a1c1",
    accentLight: "#88c0d0",
    appBg: "#242933",
    panelBg: "#2e3440",
    cardBg: "#3b4252",
    border: "#4c566a",
    text: "#eceff4",
    textSec: "#d8dee9",
    textMuted: "#9099ab",
  },
  "amber-forge": {
    accent: "#d97706",
    accentHover: "#f59e0b",
    accentLight: "#fbbf24",
    appBg: "#0c0a09",
    panelBg: "#1c1917",
    cardBg: "#292524",
    border: "#44403c",
    text: "#fafaf9",
    textSec: "#a8a29e",
    textMuted: "#78716c",
  },
  "daylight-clean": {
    accent: "#2563eb",
    accentHover: "#1d4ed8",
    accentLight: "#2563eb",
    appBg: "#f1f5f9",
    panelBg: "#ffffff",
    cardBg: "#e2e8f0",
    border: "#cbd5e1",
    text: "#0f172a",
    textSec: "#334155",
    textMuted: "#64748b",
  },
};

const MOCK_VAULT_ITEMS = [
  {
    id: "github-ent",
    name: "github.com",
    subtitle: "dev@ferrivault.app",
    category: "login",
    scope: "org",
    ownerLabel: "FerriVault Org",
    favorite: true,
    folder: "Development",
    sectionTitle: "Login Credentials",
    userLabel: "Username",
    passLabel: "Password",
    avatarBg: "linear-gradient(135deg, #1e293b, #334155)",
    avatarText: "GH",
    username: "dev@ferrivault.app",
    password: "fv!9K#mP2$vL8@nQ4_xR7",
    uri: "https://github.com/ferrivault",
    totpBase: "482 910",
    notes: "Hardware security key + RFC 6238 TOTP backup enabled. Scoped to FerriVault Org.",
    updated: "2026-11-28 14:22",
  },
  {
    id: "cloudflare-prod",
    name: "cloudflare.com",
    subtitle: "infra-admin@ferrivault.app",
    category: "login",
    scope: "org",
    ownerLabel: "FerriVault Org",
    favorite: true,
    folder: "Cloud Infra",
    sectionTitle: "Login Credentials",
    userLabel: "Username",
    passLabel: "Password",
    avatarBg: "linear-gradient(135deg, #ea580c, #f97316)",
    avatarText: "CF",
    username: "infra-admin@ferrivault.app",
    password: "Cf_Prod#8821!Oxide99$z",
    uri: "https://dash.cloudflare.com",
    totpBase: "719 304",
    notes: "DNS, Workers, and HSTS preload management for ferrivault.app.",
    updated: "2026-11-26 09:41",
  },
  {
    id: "proton-vault",
    name: "mail.proton.me",
    subtitle: "security@ferrivault.app",
    category: "login",
    scope: "personal",
    ownerLabel: "My Vault",
    favorite: false,
    folder: "Development",
    sectionTitle: "Login Credentials",
    userLabel: "Username",
    passLabel: "Password",
    avatarBg: "linear-gradient(135deg, #6d28d9, #8b5cf6)",
    avatarText: "PM",
    username: "security@ferrivault.app",
    password: "Pm$4410_Zeroize!OnDrop",
    uri: "https://mail.proton.me",
    totpBase: "105 842",
    notes: "PGP key fingerprint verified inside local KeePass backup.",
    updated: "2026-11-20 18:10",
  },
  {
    id: "stripe-corp-card",
    name: "Visa Infinite Business",
    subtitle: "Visa •••• 8492",
    category: "card",
    scope: "personal",
    ownerLabel: "My Vault",
    favorite: true,
    folder: "Personal",
    sectionTitle: "Payment Card Details",
    userLabel: "Cardholder Name",
    passLabel: "Card Number & CVV",
    avatarBg: "linear-gradient(135deg, #059669, #10b981)",
    avatarText: "$",
    username: "VICTOR GUARDIOLA",
    password: "4532 8910 3304 8492  •  Exp 09/2029  •  CVV 941",
    uri: null,
    totpBase: null,
    notes: "Dedicated card for domain renewals and release signing certificates.",
    updated: "2026-11-12 11:05",
  },
  {
    id: "rust-release-key",
    name: "Ed25519 Release Signing Key",
    subtitle: "Offline KDBX4 Protected Note",
    category: "note",
    scope: "personal",
    ownerLabel: "My Vault",
    favorite: false,
    folder: "Cloud Infra",
    sectionTitle: "Secure Note",
    userLabel: "Key Identifier",
    passLabel: "Secret Fingerprint",
    avatarBg: "linear-gradient(135deg, #0284c7, #38bdf8)",
    avatarText: "N",
    username: "FERRIVAULT_ED25519_KEY",
    password: "RWQf6L9x... [AES-256-CBC + HMAC-SHA256]",
    uri: null,
    totpBase: null,
    notes: "Signs pure-Rust Linux, Windows, and macOS release artifacts inside CI.",
    updated: "2026-11-30 19:50",
  },
  {
    id: "personal-identity",
    name: "Personal Passport & Address",
    subtitle: "Victor Guardiola",
    category: "identity",
    scope: "personal",
    ownerLabel: "My Vault",
    favorite: false,
    folder: "Personal",
    sectionTitle: "Personal Identity",
    userLabel: "Full Name",
    passLabel: "Passport / National ID",
    avatarBg: "linear-gradient(135deg, #b45309, #f59e0b)",
    avatarText: "ID",
    username: "Victor Guardiola — Barcelona, ES",
    password: "ESP-94820144-X",
    uri: null,
    totpBase: null,
    notes: "Stored offline in encrypted KeePass (.kdbx) + synced personal vault.",
    updated: "2026-10-19 08:15",
  },
];

const DICEWARE_WORDS = [
  "ferrum", "cobalt", "cipher", "shield", "anvil", "quantum",
  "harbor", "velvet", "granite", "beacon", "falcon", "obsidian",
  "tundra", "vertex", "prism", "ember", "glacier", "zenith",
  "carapace", "bastion", "nebula", "vortex", "anchor", "quartz",
];

document.addEventListener("DOMContentLoaded", () => {
  initToastSystem();
  initHeroLogoReplay();
  initOsDownloadDetector();
  initLatestReleaseFetcher();
  initMockVaultSimulator();
  initImageLightbox();
  initAccessibleTabs();
  initLivePasswordGenerator();
});

function initHeroLogoReplay() {
  const stage = document.getElementById("hero-animated-logo");
  if (!stage) return;
  stage.addEventListener("click", () => {
    stage.classList.remove("is-playing");
    void stage.offsetWidth;
    stage.classList.add("is-playing");
  });
}

/* ==========================================================================
   Toast Notification Helper
   ========================================================================== */
let toastTimeoutId = null;
function showLandingToast(message) {
  const toast = document.getElementById("landing-toast");
  if (!toast) return;
  toast.textContent = message;
  toast.classList.add("visible");
  if (toastTimeoutId) clearTimeout(toastTimeoutId);
  toastTimeoutId = setTimeout(() => {
    toast.classList.remove("visible");
  }, 3200);
}

function initToastSystem() {
  document.querySelectorAll("[data-copy-text]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const text = btn.getAttribute("data-copy-text") || "";
      if (navigator.clipboard && text) {
        navigator.clipboard.writeText(text).catch(() => {});
      }
      showLandingToast(`Copied "${text.split("\n")[0]}" to clipboard`);
    });
  });
}

/* ==========================================================================
   Automatic OS Detection for Primary Download CTA & Platform Highlight
   ========================================================================== */
function initOsDownloadDetector() {
  const labelEl = document.getElementById("primary-os-label");
  const ua = navigator.userAgent.toLowerCase();
  let detectedOs = null;

  if (ua.includes("linux")) {
    detectedOs = "linux";
    if (labelEl) labelEl.textContent = "Download for Linux (Native Binary)";
  } else if (ua.includes("mac")) {
    detectedOs = "macos";
    if (labelEl) labelEl.textContent = "Download for macOS (Apple Silicon / Intel)";
  } else if (ua.includes("win")) {
    detectedOs = "windows";
    if (labelEl) labelEl.textContent = "Download for Windows (Native .exe)";
  }

  if (detectedOs) {
    const card = document.querySelector(`[data-os-card="${detectedOs}"]`);
    if (card) {
      card.classList.add("is-current-os");
      const pill = card.querySelector(".os-detected-pill");
      if (pill) pill.hidden = false;
    }
  }
}

/* ==========================================================================
   Auto-Update Version Badge & Direct Asset Links from GitHub Releases
   ========================================================================== */
async function initLatestReleaseFetcher() {
  const heroVersionEl = document.getElementById("hero-version-text");
  const downloadBadgeEl = document.getElementById("download-version-badge");
  const allReleasesLink = document.getElementById("all-releases-link");

  try {
    const res = await fetch(
      "https://api.github.com/repos/ferrivault/ferrivault/releases/latest",
      { headers: { Accept: "application/vnd.github+json" } }
    );
    if (!res.ok) return;
    const release = await res.json();
    const tag = typeof release.tag_name === "string" ? release.tag_name.trim() : "";
    if (!tag) return;

    if (heroVersionEl) {
      heroVersionEl.textContent = `${tag} Pure-Rust Native GUI (Zero WebView) • Bitwarden & KeePass`;
    }
    if (downloadBadgeEl) {
      downloadBadgeEl.textContent = `Latest Release: ${tag}`;
    }
    if (allReleasesLink && release.html_url) {
      allReleasesLink.href = release.html_url;
    }

    const assets = Array.isArray(release.assets) ? release.assets : [];
    const findAsset = (predicate) =>
      assets.find((a) => typeof a.name === "string" && predicate(a.name.toLowerCase()));

    const assetMap = {
      "linux-appimage": findAsset((n) => n.endsWith(".appimage")),
      "linux-deb": findAsset((n) => n.endsWith(".deb")),
      "linux-rpm": findAsset((n) => n.endsWith(".rpm")),
      "linux-arch": findAsset((n) => n.endsWith(".pkg.tar.zst")),
      "windows-exe": findAsset((n) => n.endsWith(".exe")),
      "macos-arm64":
        findAsset((n) => n.endsWith(".dmg") && (n.includes("arm64") || n.includes("aarch64"))) ||
        findAsset((n) => n.includes("macos") && (n.includes("arm64") || n.includes("aarch64"))),
      "macos-x64":
        findAsset((n) => n.endsWith(".dmg") && (n.includes("x86_64") || n.includes("x64"))) ||
        findAsset((n) => n.includes("macos") && (n.includes("x86_64") || n.includes("x64"))),
    };

    Object.entries(assetMap).forEach(([key, asset]) => {
      const link = document.querySelector(`[data-release-asset="${key}"]`);
      if (link && asset?.browser_download_url) {
        link.href = asset.browser_download_url;
      } else if (link && release.html_url) {
        link.href = release.html_url;
      }
    });
  } catch {
    // Keep static fallback version & releases link when offline
  }
}

/* ==========================================================================
   Full-Size Screenshot Lightbox (<dialog>)
   ========================================================================== */
function initImageLightbox() {
  const dialog = document.getElementById("image-lightbox");
  const imgEl = document.getElementById("lightbox-img");
  const titleEl = document.getElementById("lightbox-title");
  const descEl = document.getElementById("lightbox-desc");
  const closeBtn = document.getElementById("lightbox-close");
  const prevBtn = document.getElementById("lightbox-prev");
  const nextBtn = document.getElementById("lightbox-next");
  const triggers = Array.from(document.querySelectorAll("[data-lightbox-src]"));

  if (!dialog || !imgEl || triggers.length === 0) return;

  let currentIndex = 0;

  function showSlide(index) {
    currentIndex = (index + triggers.length) % triggers.length;
    const item = triggers[currentIndex];
    imgEl.src = item.getAttribute("data-lightbox-src") || "";
    imgEl.alt = item.getAttribute("data-lightbox-alt") || "FerriVault screenshot";
    if (titleEl) titleEl.textContent = item.getAttribute("data-lightbox-title") || "FerriVault";
    if (descEl) descEl.textContent = item.getAttribute("data-lightbox-desc") || "";
  }

  triggers.forEach((trigger, idx) => {
    trigger.addEventListener("click", () => {
      showSlide(idx);
      dialog.showModal();
    });
  });

  prevBtn?.addEventListener("click", () => showSlide(currentIndex - 1));
  nextBtn?.addEventListener("click", () => showSlide(currentIndex + 1));
  closeBtn?.addEventListener("click", () => dialog.close());

  dialog.addEventListener("keydown", (e) => {
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      showSlide(currentIndex - 1);
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      showSlide(currentIndex + 1);
    }
  });
}

/* ==========================================================================
   Realistic Pure-Rust App Simulator (3-Pane Vault + Lock + Login + 8 Themes)
   ========================================================================== */
function initMockVaultSimulator() {
  let activeScope = "all";
  let activeFilter = "all";
  let searchQuery = "";
  let selectedId = MOCK_VAULT_ITEMS[0].id;
  let passwordRevealed = false;
  let totpSeconds = 24;

  const windowFrame = document.getElementById("demo-window-frame");
  const titlebar = document.getElementById("demo-titlebar");
  const screenVault = document.getElementById("demo-screen-vault");
  const screenLock = document.getElementById("demo-screen-lock");
  const screenLogin = document.getElementById("demo-screen-login");
  const screenBtns = document.querySelectorAll("[data-demo-screen]");
  const themeBtns = document.querySelectorAll("[data-demo-theme]");

  const listContainer = document.getElementById("mock-cipher-list");
  const searchInput = document.getElementById("mock-search-input");
  const scopeButtons = document.querySelectorAll("[data-vault-scope]");
  const filterButtons = document.querySelectorAll("[data-vault-filter]");

  const detailTitle = document.getElementById("mock-detail-title");
  const detailOwner = document.getElementById("mock-detail-owner");
  const detailFolder = document.getElementById("mock-detail-folder");
  const detailSectionTitle = document.getElementById("mock-detail-section-title");
  const detailAvatar = document.getElementById("mock-detail-avatar");
  const labelUser = document.getElementById("mock-label-user");
  const labelPass = document.getElementById("mock-label-pass");
  const detailUsername = document.getElementById("mock-detail-username");
  const detailPassword = document.getElementById("mock-detail-password");
  const detailUri = document.getElementById("mock-detail-uri");
  const uriSection = document.getElementById("mock-uri-section");
  const detailNotes = document.getElementById("mock-detail-notes");
  const detailUpdated = document.getElementById("mock-detail-updated");
  const totpContainer = document.getElementById("mock-totp-box");
  const totpCodeEl = document.getElementById("mock-totp-code");
  const totpTimerEl = document.getElementById("mock-totp-timer");
  const totpBarEl = document.getElementById("mock-totp-bar");
  const togglePassBtn = document.getElementById("mock-toggle-pass");

  if (!listContainer || !detailTitle || !windowFrame) return;

  function switchDemoScreen(screen) {
    const views = [
      ["vault", screenVault],
      ["lock", screenLock],
      ["login", screenLogin],
    ];
    views.forEach(([key, el]) => {
      if (!el) return;
      const isActive = key === screen;
      el.hidden = !isActive;
      el.setAttribute("aria-hidden", String(!isActive));
    });
    screenBtns.forEach((b) => {
      const isActive = b.getAttribute("data-demo-screen") === screen;
      b.classList.toggle("active", isActive);
      b.setAttribute("aria-pressed", String(isActive));
    });
  }

  screenBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      switchDemoScreen(btn.getAttribute("data-demo-screen") || "vault");
    });
  });

  // Live 8-theme switcher applied to the demo window
  function applyDemoTheme(themeId) {
    const t = DEMO_THEMES[themeId] || DEMO_THEMES["ferrivault-dark"];
    windowFrame.style.setProperty("--demo-accent", t.accent);
    windowFrame.style.setProperty("--demo-accent-hover", t.accentHover);
    windowFrame.style.setProperty("--demo-accent-light", t.accentLight);
    windowFrame.style.setProperty("--demo-app-bg", t.appBg);
    windowFrame.style.setProperty("--demo-panel-bg", t.panelBg);
    windowFrame.style.setProperty("--demo-card-bg", t.cardBg);
    windowFrame.style.setProperty("--demo-border", t.border);
    windowFrame.style.setProperty("--demo-text", t.text);
    windowFrame.style.setProperty("--demo-text-sec", t.textSec);
    windowFrame.style.setProperty("--demo-text-muted", t.textMuted);
    themeBtns.forEach((b) => {
      b.classList.toggle("active", b.getAttribute("data-demo-theme") === themeId);
    });
  }

  themeBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.getAttribute("data-demo-theme") || "ferrivault-dark";
      applyDemoTheme(id);
      showLandingToast(`Applied "${btn.title}" theme`);
    });
  });

  // Custom titlebar interactions (double-click maximize, minimize, close-to-tray)
  titlebar?.addEventListener("dblclick", () => {
    windowFrame.classList.toggle("is-maximized");
    showLandingToast(
      windowFrame.classList.contains("is-maximized")
        ? "Window maximized (double-click titlebar to restore)"
        : "Window restored"
    );
  });
  document.getElementById("demo-win-max")?.addEventListener("click", () => {
    windowFrame.classList.toggle("is-maximized");
  });
  document.getElementById("demo-win-min")?.addEventListener("click", () => {
    showLandingToast("Window minimized to taskbar");
  });
  document.getElementById("demo-win-close")?.addEventListener("click", () => {
    showLandingToast("Window hidden to System Tray (Close-to-Tray enabled)");
  });

  // Lock & Login flow inside the simulator
  document.getElementById("demo-lock-btn")?.addEventListener("click", () => {
    switchDemoScreen("lock");
    showLandingToast("Vault locked — symmetric keys zeroized in RAM");
  });
  document.getElementById("demo-logout-btn")?.addEventListener("click", () => {
    switchDemoScreen("login");
  });
  document.getElementById("demo-lock-logout")?.addEventListener("click", () => {
    switchDemoScreen("login");
  });
  document.getElementById("demo-unlock-submit")?.addEventListener("click", () => {
    switchDemoScreen("vault");
    showLandingToast("Vault decrypted in memory");
  });
  document.getElementById("demo-login-submit")?.addEventListener("click", () => {
    switchDemoScreen("vault");
    showLandingToast("Signed in via RustCrypto KDF + synced vault");
  });
  document.getElementById("demo-kdbx-submit")?.addEventListener("click", () => {
    switchDemoScreen("vault");
    showLandingToast("Opened local KeePass KDBX4 database");
  });
  document.getElementById("demo-kdbx-browse")?.addEventListener("click", () => {
    showLandingToast("Native OS file dialog (rfd) selects .kdbx database");
  });
  document.getElementById("demo-keyfile-browse")?.addEventListener("click", () => {
    showLandingToast("Native OS file dialog (rfd) selects optional keyfile");
  });
  document.getElementById("demo-open-settings")?.addEventListener("click", () => {
    showLandingToast("Settings: Security, 8 Themes & Sizing, Language (EN/ES/CA), System Tray");
  });
  document.getElementById("demo-new-item-btn")?.addEventListener("click", () => {
    showLandingToast("Create new Login, Secure Note, Card, or Identity (Ctrl+N)");
  });
  document.getElementById("demo-edit-btn")?.addEventListener("click", () => {
    showLandingToast("Editing item in native Rust form");
  });
  document.getElementById("demo-delete-btn")?.addEventListener("click", () => {
    showLandingToast("Confirmation dialog: Move item to Trash");
  });

  // Lock password reveal toggle
  const lockInput = document.getElementById("demo-lock-input");
  const lockToggle = document.getElementById("demo-lock-toggle");
  lockToggle?.addEventListener("click", () => {
    if (!lockInput) return;
    const isPwd = lockInput.type === "password";
    lockInput.type = isPwd ? "text" : "password";
    lockToggle.textContent = isPwd ? "Hide" : "Show";
  });

  // Login screen provider & region toggles
  const loginBw = document.getElementById("demo-login-bitwarden");
  const loginKp = document.getElementById("demo-login-keepass");
  document.querySelectorAll("[data-demo-provider]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const prov = btn.getAttribute("data-demo-provider");
      document.querySelectorAll("[data-demo-provider]").forEach((b) => b.classList.toggle("active", b === btn));
      if (loginBw) loginBw.style.display = prov === "bitwarden" ? "flex" : "none";
      if (loginKp) loginKp.style.display = prov === "keepass" ? "flex" : "none";
    });
  });

  document.querySelectorAll("[data-demo-region]").forEach((card) => {
    card.addEventListener("click", () => {
      document.querySelectorAll("[data-demo-region]").forEach((c) => c.classList.toggle("active", c === card));
    });
  });

  document.querySelectorAll("[data-toggle-input]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = document.getElementById(btn.getAttribute("data-toggle-input") || "");
      if (!target) return;
      const isPwd = target.type === "password";
      target.type = isPwd ? "text" : "password";
      btn.textContent = isPwd ? "Hide" : "Show";
    });
  });

  function getFilteredItems() {
    return MOCK_VAULT_ITEMS.filter((item) => {
      if (activeScope !== "all" && item.scope !== activeScope) return false;
      if (activeFilter === "favorites" && !item.favorite) return false;
      if (["login", "card", "note", "identity"].includes(activeFilter) && item.category !== activeFilter) {
        return false;
      }
      if (activeFilter.startsWith("folder:")) {
        const folderName = activeFilter.slice("folder:".length);
        if (item.folder !== folderName) return false;
      }
      if (searchQuery.trim().length > 0) {
        const q = searchQuery.toLowerCase();
        return (
          item.name.toLowerCase().includes(q) ||
          item.subtitle.toLowerCase().includes(q) ||
          item.folder.toLowerCase().includes(q) ||
          (item.uri && item.uri.toLowerCase().includes(q))
        );
      }
      return true;
    });
  }

  function renderList() {
    const items = getFilteredItems();
    listContainer.innerHTML = "";

    if (items.length === 0) {
      const empty = document.createElement("div");
      empty.style.padding = "2rem 1rem";
      empty.style.color = "var(--demo-text-muted)";
      empty.style.fontSize = "0.82rem";
      empty.style.textAlign = "center";
      empty.textContent = "No items found";
      listContainer.appendChild(empty);
      return;
    }

    if (!items.some((i) => i.id === selectedId)) {
      selectedId = items[0].id;
    }

    items.forEach((item) => {
      const row = document.createElement("button");
      row.type = "button";
      row.className = `mock-cipher-row ${item.id === selectedId ? "selected" : ""}`;
      const starHtml = item.favorite ? `<span class="cipher-star">★</span>` : "";
      const orgHtml = item.scope === "org" ? `<span class="cipher-org-pill">Org</span>` : "";
      row.innerHTML = `
        <div class="cipher-avatar" style="background: ${item.avatarBg}">${item.avatarText}</div>
        <div class="cipher-row-meta">
          <div class="cipher-row-top">
            <span class="cipher-row-title">${item.name}</span>
            ${starHtml}
            ${orgHtml}
          </div>
          <div class="cipher-row-sub">${item.subtitle}</div>
        </div>
      `;
      row.addEventListener("click", () => {
        selectedId = item.id;
        passwordRevealed = false;
        renderList();
        renderDetail();
      });
      listContainer.appendChild(row);
    });
  }

  function renderDetail() {
    const item = MOCK_VAULT_ITEMS.find((i) => i.id === selectedId) || MOCK_VAULT_ITEMS[0];
    detailTitle.textContent = item.name;
    if (detailOwner) {
      detailOwner.textContent = item.ownerLabel;
      detailOwner.className = item.scope === "org" ? "detail-owner-org" : "detail-owner-personal";
    }
    if (detailFolder) detailFolder.textContent = item.folder;
    if (detailSectionTitle) detailSectionTitle.textContent = item.sectionTitle;
    if (labelUser) labelUser.textContent = item.userLabel;
    if (labelPass) labelPass.textContent = item.passLabel;

    detailAvatar.textContent = item.avatarText;
    detailAvatar.style.background = item.avatarBg;
    detailUsername.textContent = item.username;
    detailPassword.textContent = passwordRevealed ? item.password : "••••••••••••";
    if (togglePassBtn) togglePassBtn.textContent = passwordRevealed ? "Hide" : "Show";

    if (uriSection && detailUri) {
      if (item.uri) {
        uriSection.hidden = false;
        detailUri.textContent = item.uri;
      } else {
        uriSection.hidden = true;
      }
    }

    detailNotes.textContent = item.notes;
    if (detailUpdated) detailUpdated.textContent = `Last updated: ${item.updated}`;

    if (totpContainer && totpCodeEl) {
      if (item.totpBase) {
        totpContainer.hidden = false;
        totpCodeEl.textContent = item.totpBase;
      } else {
        totpContainer.hidden = true;
      }
    }
  }

  scopeButtons.forEach((btn) => {
    btn.addEventListener("click", () => {
      activeScope = btn.getAttribute("data-vault-scope") || "all";
      scopeButtons.forEach((b) => b.classList.toggle("active", b === btn));
      renderList();
      renderDetail();
    });
  });

  filterButtons.forEach((btn) => {
    btn.addEventListener("click", () => {
      activeFilter = btn.getAttribute("data-vault-filter") || "all";
      filterButtons.forEach((b) => b.classList.toggle("active", b === btn));
      renderList();
      renderDetail();
    });
  });

  searchInput?.addEventListener("input", (e) => {
    searchQuery = e.target.value;
    renderList();
    renderDetail();
  });

  togglePassBtn?.addEventListener("click", () => {
    passwordRevealed = !passwordRevealed;
    renderDetail();
  });

  document.getElementById("mock-copy-user")?.addEventListener("click", () => {
    const item = MOCK_VAULT_ITEMS.find((i) => i.id === selectedId);
    if (item) showLandingToast(`${item.userLabel} copied (auto-clears in 30s)`);
  });
  document.getElementById("mock-copy-pass")?.addEventListener("click", () => {
    showLandingToast("Secret copied via Rust clipboard engine (auto-clears in 30s)");
  });
  document.getElementById("mock-copy-totp")?.addEventListener("click", () => {
    const code = totpCodeEl ? totpCodeEl.textContent : "482 910";
    showLandingToast(`TOTP code ${code} copied to clipboard`);
  });
  document.getElementById("mock-copy-uri")?.addEventListener("click", () => {
    showLandingToast("URI copied to clipboard");
  });
  document.getElementById("mock-launch-uri")?.addEventListener("click", () => {
    showLandingToast("Opens URI in your default system browser");
  });

  // Live RFC-6238 TOTP countdown with progress bar
  function updateTotpUi() {
    const expiring = totpSeconds <= 5;
    if (totpTimerEl) totpTimerEl.textContent = `Refreshes in ${totpSeconds}s`;
    if (totpCodeEl) totpCodeEl.classList.toggle("expiring", expiring);
    if (totpBarEl) {
      totpBarEl.style.width = `${Math.round((totpSeconds / 30) * 100)}%`;
      totpBarEl.classList.toggle("expiring", expiring);
    }
  }

  setInterval(() => {
    totpSeconds -= 1;
    if (totpSeconds <= 0) {
      totpSeconds = 30;
      MOCK_VAULT_ITEMS.forEach((it) => {
        if (it.totpBase) {
          const p1 = String(Math.floor(100 + Math.random() * 900));
          const p2 = String(Math.floor(100 + Math.random() * 900));
          it.totpBase = `${p1} ${p2}`;
        }
      });
      renderDetail();
    }
    updateTotpUi();
  }, 1000);

  switchDemoScreen("vault");
  updateTotpUi();
  renderList();
  renderDetail();
}

/* ==========================================================================
   Accessible Architecture Tabs
   ========================================================================== */
function initAccessibleTabs() {
  const tablist = document.querySelector('[focusgroup*="tablist"]');
  if (!tablist) return;

  const tabs = Array.from(tablist.querySelectorAll('[role="tab"], button'));
  const panels = tabs
    .map((tab) => document.querySelector(`[role="tabpanel"][aria-labelledby="${tab.id}"]`))
    .filter(Boolean);

  function selectTab(selectedTab) {
    for (const tab of tabs) {
      const isSelected = tab === selectedTab;
      tab.setAttribute("aria-selected", String(isSelected));
      tab.toggleAttribute("focusgroupstart", isSelected);
    }

    for (const panel of panels) {
      const isMatch = panel.getAttribute("aria-labelledby") === selectedTab.id;
      if (isMatch) {
        panel.removeAttribute("hidden");
        panel.setAttribute("tabindex", "0");
      } else {
        panel.setAttribute("hidden", "until-found");
        panel.removeAttribute("tabindex");
      }
    }
  }

  tabs.forEach((tab) => {
    tab.addEventListener("click", () => selectTab(tab));
    tab.addEventListener("focus", () => selectTab(tab));
  });
}

/* ==========================================================================
   Live CSPRNG Password & Diceware Generator Demo (Tab 2)
   ========================================================================== */
function initLivePasswordGenerator() {
  const outputEl = document.getElementById("demo-gen-output");
  const lengthInput = document.getElementById("demo-gen-length");
  const lengthLabel = document.getElementById("demo-gen-length-val");
  const modePassBtn = document.getElementById("demo-mode-password");
  const modePhraseBtn = document.getElementById("demo-mode-passphrase");
  const regenBtn = document.getElementById("demo-gen-refresh");
  const copyBtn = document.getElementById("demo-gen-copy");
  const chkUpper = document.getElementById("demo-chk-upper");
  const chkLower = document.getElementById("demo-chk-lower");
  const chkNum = document.getElementById("demo-chk-num");
  const chkSym = document.getElementById("demo-chk-sym");

  if (!outputEl || !lengthInput) return;

  let mode = "password";

  function randomUint32(max) {
    const arr = new Uint32Array(1);
    window.crypto.getRandomValues(arr);
    return arr[0] % max;
  }

  function generateNow() {
    const len = parseInt(lengthInput.value, 10) || 20;
    if (lengthLabel) lengthLabel.textContent = String(len);

    if (mode === "passphrase") {
      const wordCount = Math.max(4, Math.min(8, Math.round(len / 4)));
      const picked = [];
      for (let i = 0; i < wordCount; i++) {
        const w = DICEWARE_WORDS[randomUint32(DICEWARE_WORDS.length)];
        picked.push(w.charAt(0).toUpperCase() + w.slice(1));
      }
      picked.push(String(randomUint32(90) + 10));
      outputEl.textContent = picked.join("-");
      return;
    }

    let charset = "";
    if (chkUpper?.checked) charset += "ABCDEFGHJKLMNPQRSTUVWXYZ";
    if (chkLower?.checked) charset += "abcdefghijkmnopqrstuvwxyz";
    if (chkNum?.checked) charset += "23456789";
    if (chkSym?.checked) charset += "!@#$%^&*_-+=";
    if (!charset) charset = "abcdefghijkmnopqrstuvwxyz23456789";

    let result = "";
    for (let i = 0; i < len; i++) {
      result += charset[randomUint32(charset.length)];
    }
    outputEl.textContent = result;
  }

  lengthInput.addEventListener("input", generateNow);
  [chkUpper, chkLower, chkNum, chkSym].forEach((el) => el?.addEventListener("change", generateNow));
  regenBtn?.addEventListener("click", generateNow);
  copyBtn?.addEventListener("click", () => {
    const val = outputEl.textContent || "";
    if (navigator.clipboard && val) {
      navigator.clipboard.writeText(val).catch(() => {});
    }
    showLandingToast("Generated credential copied to clipboard");
  });

  modePassBtn?.addEventListener("click", () => {
    mode = "password";
    modePassBtn.classList.add("btn-primary");
    modePassBtn.classList.remove("btn-secondary");
    modePhraseBtn?.classList.remove("btn-primary");
    modePhraseBtn?.classList.add("btn-secondary");
    generateNow();
  });

  modePhraseBtn?.addEventListener("click", () => {
    mode = "passphrase";
    modePhraseBtn.classList.add("btn-primary");
    modePhraseBtn.classList.remove("btn-secondary");
    modePassBtn?.classList.remove("btn-primary");
    modePassBtn?.classList.add("btn-secondary");
    generateNow();
  });

  generateNow();
}
