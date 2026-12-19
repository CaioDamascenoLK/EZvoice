const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args)
const $ = (id) => document.getElementById(id)

let settings = null
let devices = []
let cable = null
let running = false
let paramsTimer = null

function option(sel, list, selected, emptyLabel) {
  sel.innerHTML = ''
  if (!list.length) {
    const o = document.createElement('option')
    o.textContent = emptyLabel
    o.value = ''
    sel.appendChild(o)
    return
  }
  for (const d of list) {
    const o = document.createElement('option')
    o.value = d.id
    o.textContent = d.name
    if (d.id === selected) o.selected = true
    sel.appendChild(o)
  }
}

async function refreshDevices() {
  const res = await invoke('list_devices')
  devices = res.devices
  cable = res.cable
  const inputs = devices.filter((d) => d.is_input && !/CABLE Output/i.test(d.name))
  const outputs = devices.filter((d) => !d.is_input && (!cable || d.id !== cable.id))
  option($('sel-input'), inputs, $('sel-input').value || settings.input_id, 'Nenhum microfone encontrado')
  option($('sel-monitor'), outputs, $('sel-monitor').value || settings.monitor_id, 'Nenhum fone encontrado')
  $('banner-cable').hidden = !!cable
  render()
}

function showError(msg) {
  const b = $('banner-error')
  b.textContent = msg || ''
  b.hidden = !msg
}

function render() {
  const btn = $('btn-power')
  btn.disabled = !cable || !$('sel-input').value
  btn.classList.toggle('on', running)
  btn.setAttribute('aria-pressed', String(running))
  $('power-label').textContent = running ? 'DESLIGAR' : 'LIGAR'
  $('state-pill').textContent = running ? 'ao vivo' : 'desligado'
  $('state-pill').classList.toggle('on', running)
  $('hint').hidden = !running
  $('sel-input').disabled = running
}

function readParams() {
  const comp = Number($('rng-comp').value) / 100
  return {
    eq: {
      highpass_hz: 80,
      presence_db: Number($('rng-presence').value),
      warmth_db: Number($('rng-warmth').value),
    },
    comp: {
      threshold_db: -12 - 14 * comp,
      ratio: 1 + 5 * comp,
      attack_ms: 5,
      release_ms: 120,
      makeup_db: 1 + 5 * comp,
    },
    gain_db: Number($('rng-gain').value),
    denoise_strength: Number($('rng-denoise').value) / 100,
  }
}

function writeParams(p) {
  $('rng-presence').value = p.eq.presence_db
  $('rng-warmth').value = p.eq.warmth_db
  $('rng-comp').value = Math.round(((p.comp.ratio - 1) / 5) * 100)
  $('rng-gain').value = p.gain_db
  $('rng-denoise').value = Math.round(p.denoise_strength * 100)
}

function sendParams() {
  clearTimeout(paramsTimer)
  paramsTimer = setTimeout(() => invoke('set_params', { p: readParams() }), 60)
}

function sendMonitor() {
  invoke('set_monitor', {
    id: $('sel-monitor').value || null,
    on: $('chk-monitor').checked,
    volume: Number($('rng-monitor').value) / 100,
  }).then(() => showError(null)).catch((e) => {
    $('chk-monitor').checked = false
    showError(String(e))
  })
}

async function togglePower() {
  if (running) {
    await invoke('stop')
    running = false
    render()
    return
  }
  try {
    await invoke('start', { inputId: $('sel-input').value })
    showError(null)
    running = true
  } catch (e) {
    showError(String(e))
  }
  render()
}

async function poll() {
  const st = await invoke('get_status')
  if (!st) return
  if (st.running !== running) {
    running = st.running
    render()
  }
  if (st.error) showError(st.error)
  $('m-latency').textContent = st.running ? Math.round(st.latency_ms) : '--'
  $('m-cpu').textContent = st.running ? Math.round(st.cpu_percent) : '--'
  const pct = st.running ? Math.max(0, Math.min(100, ((st.input_level_db + 60) / 60) * 100)) : 0
  $('m-level').style.width = pct + '%'
  if (st.running) $('denoise-off').hidden = st.denoise_available
}

async function init() {
  settings = await invoke('get_settings')
  writeParams(settings.params)
  $('chk-denoise').checked = settings.stages.Denoise !== false
  $('chk-finish').checked = settings.stages.Eq !== false
  $('chk-monitor').checked = settings.monitor_on
  $('rng-monitor').value = Math.round(settings.monitor_volume * 100)
  $('hotkey').textContent = settings.hotkey_toggle
  await refreshDevices()

  $('btn-power').addEventListener('click', togglePower)
  $('btn-cable').addEventListener('click', () => invoke('open_cable_page'))
  $('sel-input').addEventListener('change', render)
  $('chk-denoise').addEventListener('change', (e) => invoke('set_stage', { id: 'Denoise', on: e.target.checked }))
  $('chk-finish').addEventListener('change', (e) => {
    for (const id of ['Eq', 'Compressor', 'Gain']) invoke('set_stage', { id, on: e.target.checked })
  })
  for (const id of ['rng-denoise', 'rng-warmth', 'rng-presence', 'rng-comp', 'rng-gain']) {
    $(id).addEventListener('input', sendParams)
  }
  $('chk-monitor').addEventListener('change', sendMonitor)
  $('sel-monitor').addEventListener('change', sendMonitor)
  $('rng-monitor').addEventListener('change', sendMonitor)

  window.__TAURI__.event.listen('engine-toggled', (ev) => {
    if (ev.payload) showError(ev.payload)
    poll()
  })

  setInterval(poll, 250)
  setInterval(() => { if (!running) refreshDevices() }, 3000)
}

init()
