// Light, dark or system colors. This runs in <head>, so that a page never flashes the wrong ones.
{
  const KEY = 'aornos-theme', root = document.documentElement
  let theme = 'system'      // for this page only, if the browser won't store it
  const read = () => { try { theme = localStorage.getItem(KEY) ?? theme } catch {} }
  const apply = () => {
    if (!['light', 'dark'].includes(theme)) theme = 'system'
    if (theme === 'system') delete root.dataset.theme
    else root.dataset.theme = theme
    const choice = document.getElementById('theme')
    if (choice) choice.value = theme
  }
  read()
  apply()
  document.addEventListener('DOMContentLoaded', () => {
    apply()
    document.getElementById('theme').onchange = e => {
      theme = e.target.value
      try { localStorage.setItem(KEY, theme) } catch {}
      apply()
    }
  })
  // Other open pages change along with this one.
  addEventListener('storage', e => { if (e.key === KEY || e.key === null) { theme = e.newValue ?? 'system'; apply() } })
}
