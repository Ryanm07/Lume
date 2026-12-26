// Som do YouTube Music: o player oficial do YouTube, sem o resto do site, ou o da página do YouTube Music, sempre escondida.
// O Lume só dá ordens a ele e lê em que ponto está. Não mexe em anúncios e não baixa áudio.
(() => {
  const page = location.host === 'music.youtube.com';
  if (!page && !(location.host === 'www.youtube.com' && location.pathname.startsWith('/embed/')) || window.top !== window || window.__lume) return;
  const player = () => document.getElementById('movie_player');
  const num = x => (Number.isFinite(x) ? x : 0);
  // `turn` diz de qual pedido é cada aviso.
  let turn = 0, error = 0, held = 0, size = 'tiny', level = window.__volume ?? -1, last = '', tuned = false, sound = null, best = 0, tag = 0, high = false, offer = false, asked = '', heard = '', lights = 0, fade = 0, rise = 0, gain = 1, ramp = 0;
  // Sem o clipe na tela, a imagem vem no menor tamanho que existe. O som é o mesmo.
  const fit = () => player()?.setPlaybackQualityRange?.(size, size);
  const loud = () => {
    const p = player();
    if (level < 0 || !p?.setVolume) return;
    if (level > 0) p.unMute?.();
    p.setVolume(want());
  };
  // Transição: na metade final do tempo escolhido o som some, e a música seguinte entra subindo. Anúncio não muda.
  const want = () => Math.round(level * gain);
  // O player arredonda a duração; a do vídeo é a exata.
  const end = p => {
    const d = num(p.getDuration?.()), v = num(document.querySelector('video')?.duration);
    return Math.abs(d - v) < 2 ? v : d;
  };
  const left = p => (end(p) - num(p.getCurrentTime?.())) / (p.getPlaybackRate?.() || 1);
  const busy = p => p.classList.contains('ad-showing');
  const slope = () => {
    const p = player(), half = fade / 2;
    if (!p?.getDuration) return;
    let k = 1;
    if (rise && !busy(p)) {
      // Logo depois da troca, o player ainda conta o tempo da música anterior.
      const at = num(p.getCurrentTime());
      if (at < half) k = at / half;
      else if (Date.now() - rise < 1500) k = 0;
      else rise = 0;
    }
    // O último instante já fica mudo, para a troca não cortar o som.
    if (half && !busy(p) && num(p.getDuration()) > fade) k = Math.min(k, (left(p) - 0.4) / half);
    k = Math.max(0, Math.min(1, k));
    if (Math.round(level * k) !== want()) gain = k, loud();
    else gain = k;
    if (near(p)) tell(true);
  };
  const near = p => fade > 0 && !busy(p) && p.getPlayerState?.() === 1 && num(p.getDuration?.()) > fade && left(p) < 0.4 && (!asked || p.getVideoData?.()?.video_id === asked);
  // Legenda e velocidade do clipe, pelos comandos do próprio player.
  let subs = false, rate = 1, dubbed = '', wish = '', tries = 0;
  const tracks = p => p?.getPlayerResponse?.()?.captions?.playerCaptionsTracklistRenderer?.captionTracks ?? [];
  const dress = () => {
    const p = player();
    if (!p?.setPlaybackRate || p.classList.contains('ad-showing')) return;
    if (p.getPlaybackRate() !== rate) p.setPlaybackRate(rate);
    if (!tracks(p).length || !p.isSubtitlesOn || !p.toggleSubtitles) return;
    const id = p.getVideoData?.()?.video_id;
    // Poucas tentativas por vídeo e por escolha: se o player recusar, não fica piscando.
    if (wish !== id + subs) wish = id + subs, tries = 0;
    if (p.isSubtitlesOn() !== subs && tries++ < 3) p.toggleSubtitles();
    // No idioma do Lume, se houver; senão, a que o YouTube escolher.
    if (!subs) return void (dubbed = '');
    const all = p.getOption?.('captions', 'tracklist', { includeAsr: true });
    if (!all?.length || dubbed === id || !p.isSubtitlesOn()) return;
    dubbed = id;
    const want = window.__lang ?? 'pt-BR', mine = all.find(t => t.languageCode === want) ?? all.find(t => t.languageCode.slice(0, 2) === want.slice(0, 2));
    if (mine) p.setOption('captions', 'track', mine);
  };
  // Equalizador: só existe se a pessoa ligar. Sem ele, o som nem passa por aqui.
  let curve = null, room, wired, source, amp, peaks, linked, deaf = false, waits = 0;
  const wire = () => {
    const v = document.querySelector('video');
    if (deaf || !v || !curve && !source) return;
    try {
      if (room && room.state !== 'running' && wired) room.resume();
      if (v !== wired) {
        if (!curve || !/^blob:/.test(v.currentSrc)) return;
        if (!room) {
          room = new AudioContext({ latencyHint: 'playback' });
          room.onstatechange = wire;
        }
        // Com o som ainda preso, ligar o vídeo aqui deixaria a música muda.
        if (room.state !== 'running') {
          room.resume();
          if (++waits > 20) deaf = true;
          return;
        }
        const s = room.createMediaElementSource(v);
        source?.disconnect();
        source = s, wired = v, linked = undefined;
        if (!amp) {
          amp = room.createGain();
          peaks = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000].map(f => {
            const p = room.createBiquadFilter();
            p.type = 'peaking', p.frequency.value = f, p.Q.value = 1.41, p.gain.value = 0;
            return p;
          });
          peaks.reduce((a, b) => (a.connect(b), b), amp).connect(room.destination);
        }
      }
      if (linked !== !!curve) {
        source.disconnect();
        source.connect(curve ? amp : room.destination);
        linked = !!curve;
      }
      if (curve) [amp, ...peaks].forEach((n, i) => n.gain.setTargetAtTime(curve[i], room.currentTime, 0.03));
    } catch {
      deaf = true;
      try { source?.disconnect(), source?.connect(room.destination); } catch {}
    }
  };
  // Em que qualidade está tocando, para mostrar nos Ajustes.
  const listen = p => {
    const now = p.getVideoStats?.()?.afmt, id = p.getVideoData?.()?.video_id, key = id + now;
    // Logo depois da troca, o player ainda fala da música anterior.
    if (!now || key === heard || asked && id !== asked) return;
    const all = p.getPlayerResponse?.()?.streamingData?.adaptiveFormats, f = all?.find(f => f.itag == now);
    if (!f) return;
    heard = key;
    tag = +now, high = f.audioQuality === 'AUDIO_QUALITY_HIGH', offer = all.some(f => f.audioQuality === 'AUDIO_QUALITY_HIGH');
    best = Math.round(Math.max(...all.filter(f => /^audio/.test(f.mimeType)).map(f => f.averageBitrate || f.bitrate || 0)) / 1000);
    sound = [/opus/.test(f.mimeType) ? 1 : /mp4a/.test(f.mimeType) ? 2 : 0, Math.round((f.averageBitrate || f.bitrate || 0) / 1000), +f.audioSampleRate || 0];
  };
  // As cores das beiradas do clipe, para a luz em volta dele: 5 em cima, 3 à direita, 5 embaixo e 3 à esquerda.
  const zones = [];
  for (let i = 0; i < 5; i++) zones.push([i * 3.2, 0, 3.2, 3]);
  for (let i = 0; i < 3; i++) zones.push([12, i * 3, 4, 3]);
  for (let i = 4; i >= 0; i--) zones.push([i * 3.2, 6, 3.2, 3]);
  for (let i = 2; i >= 0; i--) zones.push([0, i * 3, 4, 3]);
  let pen;
  const look = () => {
    const v = document.querySelector('video');
    if (!v || v.readyState < 2 || v.paused || player()?.classList.contains('ad-showing')) return;
    if (!pen) {
      const c = document.createElement('canvas');
      c.width = 16, c.height = 9;
      pen = c.getContext('2d', { willReadFrequently: true });
    }
    try {
      pen.drawImage(v, 0, 0, 16, 9);
      const d = pen.getImageData(0, 0, 16, 9).data;
      const glow = zones.map(([x0, y0, w, h]) => {
        let r = 0, g = 0, b = 0, n = 0;
        for (let y = y0; y < y0 + h; y++) for (let x = Math.floor(x0); x < x0 + w; x++) {
          // As faixas pretas do vídeo quase não contam.
          const i = (y * 16 + x) * 4, k = 6 + Math.max(d[i], d[i + 1], d[i + 2]);
          r += d[i] * k, g += d[i + 1] * k, b += d[i + 2] * k, n += k;
        }
        return Math.round(r / n) << 16 | Math.round(g / n) << 8 | Math.round(b / n);
      });
      window.ipc.postMessage(JSON.stringify({ glow }));
    } catch { clearInterval(lights), lights = 0; }
  };
  const tell = force => {
    const p = player(), premium = window.ytcfg?.get?.('IS_SUBSCRIBER') ?? null, ready = !!p?.loadVideoById && (!page || premium !== null), now = p?.getPlayerState?.();
    if (ready && !tuned) {
      tuned = true;
      p.addEventListener('onError', e => { error = +(e?.data ?? e) || 1; tell(true); });
      p.addEventListener('onStateChange', () => tell(true));
      fit(), loud();
      // O primeiro vídeo pode ter sido recusado antes de haver quem ouvisse.
      if (now === -1 && p.getVideoData?.()?.errorCode) error = 1;
    }
    // Pausada enquanto ainda carregava: não pode começar sozinha.
    if (now === 1 && held && Date.now() - held < 8000) p.pauseVideo();
    if (now === 1) listen(p), dress(), (wired !== document.querySelector('video') || room?.state !== 'running') && wire();
    // A página tem o volume dela; vale o do Lume.
    if (page && now === 1 && level >= 0 && p.getVolume?.() !== want()) loud();
    const s = { turn, ready, playing: now === 1, waiting: now === 3 || now === -1, ended: now === 0, near: !!p?.getDuration && near(p), pos: num(p?.getCurrentTime?.()), secs: num(p?.getDuration?.()), ad: !!p?.classList.contains('ad-showing'), error, sound, best, captions: tracks(p).length > 0, eq: deaf ? 2 : linked ? 1 : 0, tag, high, offer, premium, member: window.ytcfg?.get?.('LOGGED_IN') ?? null, lines: now === 1 ? num(document.querySelector('video')?.videoHeight) : 0 };
    const k = JSON.stringify({ ...s, pos: 0 });
    if (force || s.playing || k !== last) window.ipc.postMessage(JSON.stringify({ beat: s }));
    last = k;
  };
  window.__lume = {
    // `rich`: pede a faixa alta, como a página do YouTube Music faz para quem assina. Quem libera é o YouTube.
    load(id, at, n, rich, soft) {
      turn = n, error = held = 0, asked = id, heard = '', sound = null, best = tag = 0, high = offer = false;
      // Escolhida pela pessoa, a música entra direto; na sequência, sobe aos poucos.
      rise = soft && fade > 0 ? Date.now() : 0, gain = rise ? 0 : 1, loud();
      fit();
      const p = player();
      if (rich === undefined || !p?.loadVideoByPlayerVars) return p?.loadVideoById({ videoId: id, startSeconds: at });
      const vars = { video_id: id, start: at, aac_high: rich };
      if (page) vars.audio_only = '1';
      p.loadVideoByPlayerVars(vars);
    },
    play() { held = 0; player()?.playVideo(); },
    pause() { held = Date.now(); player()?.pauseVideo(); },
    seek(t) { player()?.seekTo(t, true); },
    volume(x) { level = x; loud(); },
    dress(s, r) { subs = s, rate = r; dress(); },
    tune(c) { curve = c, wire(); },
    fade(s) {
      fade = s, clearInterval(ramp), ramp = s ? setInterval(slope, 80) : 0;
      if (!s) rise = 0, gain = 1, loud();
    },
    glow(ms) { clearInterval(lights), lights = ms ? setInterval(look, ms) : 0; },
    size(s) {
      // Ao pedir uma imagem maior, o player às vezes recomeça o vídeo: devolve ao ponto em que estava.
      const p = player(), at = num(p?.getCurrentTime?.()), mine = turn, since = Date.now();
      size = s, fit();
      const watch = setInterval(() => {
        const now = num(p?.getCurrentTime?.()), gone = (Date.now() - since) / 1000;
        if (turn !== mine || gone > 3) return clearInterval(watch);
        if (at > 1 && now < at - 0.5 && p.getPlayerState() === 1) clearInterval(watch), p.seekTo(at, true);
      }, 60);
    },
  };
  // Com o teclado no clipe, Esc continua valendo para o Lume.
  addEventListener('keydown', e => e.key === 'Escape' && window.ipc.postMessage('{"esc":true}'), true);
  setInterval(tell, 500);
})();
