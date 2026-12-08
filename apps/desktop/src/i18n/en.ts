import type { ImportReport } from "../ipc";
import type { Messages } from "./id";

const plural = (count: number, one: string, many = `${one}s`) => `${count} ${count === 1 ? one : many}`;

function notAdded({ existing, skipped }: ImportReport): string[] {
  const names = skipped.map(({ name, reason }) => `${name} (${reason})`);
  return [
    ...(existing > 0 ? [`${plural(existing, "host")} already here and left unchanged`] : []),
    ...(names.length > 0 ? [`skipped: ${names.join(", ")}`] : []),
  ];
}

export const en: Messages = {
  locale: "en-GB",

  common: {
    cancel: "Cancel",
    close: "Close",
    save: "Save",
    edit: "Edit",
    delete: "Delete",
    add: "Add",
    done: "Done",
    ungrouped: "Ungrouped",
  },

  app: {
    pickHost: "Pick a host on the left to connect.",
    closeTab: (name) => `Close ${name}`,
    themeCopied: (path) => `Edit this theme in ${path}`,
    minimize: "Minimize",
    maximize: "Maximize",
    restore: "Restore",
  },

  shortcuts: {
    hint: "Click a shortcut, then press the new combination. Esc cancels, Backspace turns it off.",
    global: "Anywhere",
    terminal: "While a terminal is active",
    recording: "Press a combination…",
    none: "None",
    change: (action) => `Change the shortcut for ${action}`,
    reset: (combo) => `Reset to ${combo}`,
    problems: {
      reserved: (combo) => `${combo} is used for pasting or copying, so it can't be used.`,
      needsModifier: "Use Ctrl or Alt, or F1–F12, so it doesn't get in the way of typing in the terminal.",
      taken: (combo, other) => `${combo} is already used for "${other}".`,
    },
    actions: {
      openManager: "Open Manage hosts",
      openSettings: "Open Settings",
      fontBigger: "Larger terminal font",
      fontSmaller: "Smaller terminal font",
      fontReset: "Reset terminal font size",
      injectSudo: "Send sudo password",
      injectRoot: "Send root password",
      terminalSearch: "Find in terminal",
      copy: "Copy selected text",
    },
  },

  export: {
    button: "Export",
    tip: "Save the host list to a .json file (Ctrl+E). Passwords are not included",
    title: "Export hosts",
    scope: "Hosts to export",
    all: "All hosts",
    shown: "Shown in the list",
    picked: "Selected",
    count: (count) => plural(count, "host"),
    preview: "File content",
    hint: "No passwords. Can be imported by this version of TermUL and by the Java version.",
    copy: "Copy",
    save: "Save…",
    copied: (count) => `Copied ${plural(count, "host")} as JSON.`,
    saved: (count, path) => `Exported ${plural(count, "host")} to ${path}`,
  },

  import: {
    button: "Import",
    tip: "From the Java version of TermUL on this PC, or from a profile file (.json)",
    title: "Import hosts",
    javaFound: "The Java version of TermUL was found on this PC. Choose what to import from.",
    options: {
      java: {
        title: "TermUL Java version",
        detail: "All hosts, host keys and the password vault of the Java version on this PC. Its data is not changed.",
      },
      file: {
        title: "Profile file (.json)",
        detail: "A TermUL export file or profiles.json. Only the host list; passwords are not included.",
      },
    },
    fileResult: (hosts) =>
      `Import finished: ${[`added ${plural(hosts.added, "host")}`, ...notAdded(hosts)].join("; ")}.`,
    javaResult: ({ hosts, keysAdded, keysSkipped }, vault) => {
      const added = `added ${plural(hosts.added, "host")} and ${plural(keysAdded, "host key")}`;
      const parts = [added, ...notAdded(hosts)];
      if (keysSkipped > 0) {
        parts.push(`skipped ${plural(keysSkipped, "host key")} of hosts already known with another key`);
      }
      const vaults: Record<typeof vault, string> = {
        missing: "The Java version has no vault, so no passwords were imported.",
        imported: "The password vault was imported too; its master password is the same as in the Java version.",
        unchanged: "The password vault already matches the Java version.",
        kept: "The password vault was not replaced.",
      };
      return `Import finished: ${parts.join("; ")}. ${vaults[vault]}`;
    },
  },

  panel: {
    search: "Search hosts",
    editHost: (name) => `Edit ${name}`,
    noMatch: "No matching hosts.",
    empty: "No hosts yet.",
    manage: "Manage hosts",
    settings: "Settings",
    log: "Log",
    lockVault: "Lock vault",
    unlockVault: "Unlock vault",
  },

  settings: {
    title: "Settings",
    close: "Close (Esc)",
    sections: {
      appearance: "Appearance",
      terminal: "Terminal",
      shortcuts: "Shortcuts",
      security: "Security",
      general: "General",
      about: "About",
    },
    saved: "Changes apply and save immediately.",
    nothingHere: "No settings in this section for this OS yet.",
    language: "Language",
    languageHint: "Language of menus and buttons. Connection messages and password dialogs are still in Indonesian.",
    theme: "Theme",
    themeHint: "Colors and shapes of the whole app. Copy a theme to change it yourself.",
    myThemes: "My themes",
    builtIn: "Built-in",
    copyTheme: "Copy theme",
    icons: "Icons",
    iconsHint: "Style of the icons on buttons and menus.",
    backdrop: "Backdrop",
    backdropHint: "Effect behind the window. Blur, Acrylic, and Mica show the desktop behind it faintly.",
    backdrops: { none: "No blur", blur: "Blur", acrylic: "Acrylic", mica: "Mica" },
    opacity: "Background opacity",
    opacityHint: "How solid the terminal background is. Text stays fully opaque.",
    uiFont: "Window font",
    uiFontHint: "Font of menus, buttons, and forms.",
    uiFontSample: "Manage hosts · Connect · Settings 0123456789",
    uiFontSize: "Window font size",
    followTheme: (font) => (font ? `Follow theme (${font})` : "Follow theme"),
    font: "Terminal font",
    fontHint: "Only installed monospace fonts are listed.",
    defaultFont: (font) => `Default (${font})`,
    fontMissing: (font) => `${font} (not installed)`,
    fontSize: "Terminal font size",
    image: "Background image",
    imageHint: "Shown behind the terminal text, following the background opacity.",
    imageKinds: { none: "No image", file: "Image file", wallpaper: "Desktop wallpaper" },
    imageFile: "Image file",
    imageNone: "Not chosen yet",
    imagePick: "Choose image…",
    imageVisibility: "Image visibility",
    imageVisibilityHint: "Lower values cover it more with the theme background, so text stays readable.",
    imageBlur: "Image blur",
    scrollback: "Scrollback lines",
    scrollbackHint: "Number of lines you can scroll back, per tab.",
    remember: "Remember vault on this PC",
    rememberHint: "The vault opens without the master password while you use this Windows account",
    noVault: "No vault yet. It is created when the first password is saved from the host form.",
  },

  updates: {
    version: (version) => `TermUL ${version}`,
    check: "Check for updates",
    checking: "Checking…",
    notChecked: "The version you are using.",
    latest: "This is the latest version.",
    available: (version) => `Version ${version} is available.`,
    show: "View update",
    badge: (version) => `Update ${version}`,
    auto: "Check for updates automatically",
    autoHint: "When the app opens and every 12 hours, through GitHub. Nothing is installed by itself.",
    whatsNew: "What's new",
    whatsNewHint: "Release notes for the last 10 versions, in Indonesian.",
    showWhatsNew: "See what's new",
    updated: (version) => `TermUL has been updated to version ${version}.`,
    title: (version) => `Update ${version} is available`,
    running: (version) =>
      `You are using version ${version}. Download the installer from the release page, close TermUL, then run it.`,
    heading: (version) => `Version ${version}`,
    versions: "Versions",
    inUse: "in use",
    test: "Test release",
    noNotes: "There are no notes for this version.",
    later: "Later",
    openPage: "Open release page",
  },

  form: {
    newTitle: "New host",
    editTitle: "Edit host",
    name: "Name",
    group: "Folder",
    groupHint: "e.g. Production/Backend",
    host: "Host address",
    port: "Port",
    username: "Username",
    auth: "Sign-in",
    authMethods: {
      AGENT: "Key in ~/.ssh, then password",
      KEY: "Private key file",
      PASSWORD: "Password",
    },
    keyPath: "Private key location",
    jump: "Jump host",
    noJump: "No jump host",
    environment: "Environment",
    environments: {
      NONE: "Not set",
      DEV: "Development",
      STAGING: "Staging",
      PROD: "Production",
    },
    sensitive: "Sensitive host",
    sensitiveAuto: "Yes if production",
    yes: "Yes",
    no: "No",
    directory: "Start directory",
    notes: "Notes (no passwords here)",
  },

  secrets: {
    title: "Passwords (stored encrypted in the vault)",
    kinds: {
      login: "Login",
      passphrase: "Key passphrase",
      sudo: "sudo",
      root: "root",
    },
    stored: "Stored",
    waiting: "Filled in, waiting for Save",
    missing: "Not set",
    fill: "Set",
    replace: "Replace",
  },

  log: {
    title: "Application log",
    level: "Log level",
    allLevels: "All levels",
    problems: "WARN and ERROR",
    search: "Search the log",
    openFolder: "Open folder",
    close: "Close log",
    entries: "Log entries",
    noMatch: "No matching entries.",
    empty: "No entries yet.",
  },

  terminal: {
    connecting: (host) => `Connecting to ${host}…`,
    reconnect: "Reconnect (Enter)",
    search: "Search the terminal",
    notFound: "Not found",
    previous: "Previous",
    next: "Next",
    closeSearch: "Close search",
  },

  toast: {
    dismiss: "Dismiss notification",
    dismissFor: (title) => `Dismiss notification for ${title}`,
    showTab: "Open tab",
    showLog: "View log",
  },

  paste: {
    title: (host) => `Paste into ${host}?`,
    body: (lines) =>
      `This host is sensitive. The text has ${plural(lines, "line")} and can run immediately.`,
    more: (lines) => `… (+${plural(lines, "line")})`,
    accept: "Paste",
  },

  manager: {
    title: "Manage hosts",
    close: "Close (Esc)",
    search: "Search name, address or username (Ctrl+F)",
    count: (shown, total) =>
      shown === total ? plural(total, "host") : `${shown} of ${plural(total, "host")}`,
    newHost: "New host",
    sort: "Reorder",
    sortDone: "Done reordering",
    sortHint: (group) =>
      `Set the order of hosts in ${group} with the arrow buttons, or Alt+↑ and Alt+↓. Pick another folder on the left to continue.`,
    moveUp: (name) => `Move ${name} up`,
    moveDown: (name) => `Move ${name} down`,
    views: "Views",
    all: "All hosts",
    favorites: "Favorites",
    recent: "Last used",
    groups: "Folders",
    manageGroups: "Manage folders…",
    list: "Host list",
    columnName: "Name",
    columnAddress: "Address",
    columnAuth: "Sign-in",
    badges: { AGENT: "~/.ssh", KEY: "key", PASSWORD: "password" },
    badgeJump: "jump",
    addFavorite: "Add to favorites",
    removeFavorite: "Remove from favorites",
    emptyView: "No hosts here yet.",
    nothingSelected: "No host selected.",
    recentRank: (rank) =>
      rank === null ? "Not used recently" : rank === 1 ? "Most recently used" : `Last used: #${rank}`,
    connection: "Connection",
    noJump: "None (direct)",
    usedBy: "Jump host for",
    homeDirectory: "Home directory",
    secrets: "Passwords in vault",
    noSecrets: "None",
    secretNames: { login: "login", passphrase: "passphrase", sudo: "sudo", root: "root" },
    sensitiveOn: "Yes, pastes are confirmed",
    notes: "Notes",
    connect: "Connect",
    duplicate: "Duplicate",
    copyName: (name, number) => (number === 1 ? `${name} (copy)` : `${name} (copy ${number})`),
    duplicated: "Copy created. Passwords are not copied.",
    selected: (count) => `${plural(count, "host")} selected`,
    selectedHint: "Connect opens one tab for each host.",
    connectMany: (count) => `Connect ${plural(count, "host")}`,
    moveTo: "Move to folder",
    chooseGroup: "Choose a folder…",
    moved: (count, group) => `Moved ${plural(count, "host")} to ${group}`,
    saved: (name) => `${name} saved`,
    discardTitle: "Discard changes?",
    discardBody: "The form has not been saved yet.",
    discard: "Discard",
    deleteTitle: (names) => (names.length === 1 ? `Delete ${names[0]}?` : `Delete ${names.length} hosts?`),
    deleteBody:
      "This removes the host and its vault passwords from this computer. Nothing changes on the server.",
    deleted: (count) => `Deleted ${plural(count, "host")}`,
    hint: "Ctrl+click or Shift+click to select several · Enter connect · F2 edit · Del delete",
  },

  test: {
    button: "Test",
    tip: "Try to sign in, then close the connection right away",
    running: "Testing the connection…",
    works: "Connection works",
    notTested: "Sign-in not tested",
    failed: { connect: "Connection failed", hostKey: "Host key rejected", login: "Sign-in failed" },
    connecting: (address) => `Connecting to ${address} and checking its host key`,
    reached: (address, millis) => `Reached ${address} in ${millis} ms, host key matches known_hosts`,
    loggingIn: (username) => `Signing in as ${username}`,
    closing: "Closing the test session",
    signedIn: (username, password) => `Signed in as ${username} with ${password ? "password" : "key"}`,
    closed: "The test session has been closed",
    sudoNotTested: "Sudo and root passwords are not tested here",
    newHostKey: (host, fingerprint) =>
      `The host key of ${host} is not known yet (${fingerprint}). You will be asked to verify it the first time you connect.`,
    secretMissing: (address) =>
      `The password or passphrase for ${address} is not in the vault, or the vault was not opened.`,
    hints: {
      connect: "Check the address and port, or set a jump host if this server is not directly reachable.",
      hostKey: "Someone may be intercepting the connection. Check with the server admin before connecting.",
      login: "Check the username, password or private key.",
    },
    dismiss: "Dismiss test result",
  },

  groups: {
    title: "Manage folders",
    subtitle: "The order here is used in the host list.",
    hosts: (count) => plural(count, "host"),
    empty: "No folders yet.",
    name: "Folder name",
    newGroup: "New folder",
    rename: (name) => `Rename ${name}`,
    renameShort: "Rename",
    remove: (name) => `Delete ${name}`,
    confirmDelete: (name, hosts) =>
      hosts === 0
        ? `Delete folder ${name} and its subfolders?`
        : `Delete folder ${name} and its subfolders? ${plural(hosts, "host")} inside will become ungrouped.`,
  },
};
