const clips = {
  editor: 'The editor zooms in on two clicks in a sample travel page.',
  privacy: 'Windows OCR finds a sample email address and password. Two opaque masks cover them.'
}

export function mountTour(root) {
  const video = root.querySelector('video')
  const controls = root.querySelector('.controls')
  const toggle = root.querySelector('.player')
  const expand = root.querySelector('.expand')
  const choices = root.querySelectorAll('[data-clip]')
  const reduce = matchMedia('(prefers-reduced-motion: reduce)')
  const update = () => {
    toggle.querySelector('use').setAttribute('href', video.paused ? '#play' : '#pause')
    toggle.setAttribute('aria-label', video.paused ? 'Play demo' : 'Pause demo')
  }
  const play = async () => {
    try {
      await video.play()
    } catch {
      update()
    }
  }

  video.controls = false
  controls.hidden = false
  video.addEventListener('play', update)
  video.addEventListener('pause', update)
  video.addEventListener('error', () => {
    video.controls = true
    toggle.hidden = true
  })
  toggle.addEventListener('click', () => video.paused ? play() : video.pause())
  for (const choice of choices) {
    choice.addEventListener('click', () => {
      if (choice.getAttribute('aria-pressed') === 'true') return
      const next = choice.dataset.clip
      const wasPlaying = !video.paused
      video.pause()
      video.poster = next + '.png'
      expand.href = video.src = next + '.mp4'
      video.setAttribute('aria-label', clips[next])
      video.controls = false
      toggle.hidden = false
      for (const button of choices) button.setAttribute('aria-pressed', String(button === choice))
      if (wasPlaying) play()
    })
  }
  reduce.addEventListener('change', () => { if (reduce.matches) video.pause() })
  if (!reduce.matches && !navigator.connection?.saveData) play()
}
