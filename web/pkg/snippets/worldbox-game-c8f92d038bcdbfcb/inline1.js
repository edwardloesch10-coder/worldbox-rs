
export function wb_take_way_out(ways) {
  if (typeof window !== 'undefined' && typeof window.__wbTakeWayOut === 'function') {
    return String(window.__wbTakeWayOut(String(ways || '')) || '');
  }
  return '';
}
