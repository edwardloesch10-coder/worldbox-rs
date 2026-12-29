
export function wb_open_bar_menu() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenBarMenu === 'function') window.__wbOpenBarMenu();
}
export function wb_open_gun_shop() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenGunShop === 'function') window.__wbOpenGunShop();
}
export function wb_open_bank() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenBank === 'function') window.__wbOpenBank();
}
export function wb_open_cars() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenCars === 'function') window.__wbOpenCars();
}
export function wb_open_grocer() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenGrocer === 'function') window.__wbOpenGrocer();
}
export function wb_open_auction() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenAuction === 'function') window.__wbOpenAuction();
}
export function wb_open_casino(game) {
  if (typeof window !== 'undefined' && typeof window.__wbOpenCasino === 'function') window.__wbOpenCasino(game);
}
