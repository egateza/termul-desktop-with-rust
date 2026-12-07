/**
 * xterm.js membuat elemen <style> sendiri, yang diblokir CSP `style-src 'self'`. Daripada membuka 'unsafe-inline',
 * elemen itu diberi nonce yang dipasang Tauri di index.html. Nonce ini hanya berlaku untuk style, bukan script.
 */
export function allowXtermStyles(): void {
  const nonce = document.querySelector<HTMLStyleElement>("#csp-nonce")?.nonce;
  if (!nonce) {
    return; // Mode dev: halaman dilayani Vite tanpa CSP.
  }
  const createElement = document.createElement.bind(document);
  document.createElement = (tag: string, options?: ElementCreationOptions): HTMLElement => {
    const element = createElement(tag, options);
    if (element instanceof HTMLStyleElement) {
      element.nonce = nonce;
    }
    return element;
  };
}
