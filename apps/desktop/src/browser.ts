const FUNCTION_KEYS = ["F3", "F5", "F7"];
const CTRL_KEYS = ["f", "g", "j", "o", "p", "r", "s", "u"];

/**
 * Mematikan perilaku browser yang tidak cocok untuk aplikasi. Yang terpenting reload: semua tab akan hilang dari UI.
 * Event-nya tetap diteruskan, jadi terminal masih menerima tombol seperti Ctrl+R.
 */
export function disableBrowserShortcuts(): void {
  window.addEventListener(
    "keydown",
    (event) => {
      const withCtrl = event.ctrlKey && !event.altKey && CTRL_KEYS.includes(event.key.toLowerCase());
      if (withCtrl || FUNCTION_KEYS.includes(event.key)) {
        event.preventDefault();
      }
    },
    { capture: true },
  );
  // Menu klik kanan berisi Reload. Di kolom isian menunya hanya berisi potong, salin, dan tempel.
  window.addEventListener("contextmenu", (event) => {
    const field = event.target instanceof Element && event.target.closest("input, textarea");
    if (!field || field.closest(".xterm")) {
      event.preventDefault();
    }
  });
}
