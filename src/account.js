// Parte da conta: só roda na página oficial do YouTube Music, aberta por instantes.
// Faz os pedidos pelo cliente da própria página. Não lê cookies nem senha.
(() => {
  if (location.host !== 'music.youtube.com' || window.top !== window || window.__lume) return;
  const net = () => document.querySelector('ytmusic-app')?.networkManager;
  const send = m => window.ipc.postMessage(JSON.stringify(m));
  window.__lume = {
    ask(id, path, body) {
      Promise.resolve().then(() => net().fetch('/' + path, body)).then(data => send({ id, data }), e => send({ id, error: String(e?.message ?? e?.status ?? e).slice(0, 200) }));
    },
    login() {
      const own = document.querySelector('a[href^="https://accounts.google.com/ServiceLogin"]')?.href;
      const back = 'https://www.youtube.com/signin?action_handle_signin=true&app=desktop&next=' + encodeURIComponent('https://music.youtube.com/');
      location.assign(own ?? 'https://accounts.google.com/ServiceLogin?service=youtube&passive=true&continue=' + encodeURIComponent(back));
    },
  };
  const wait = setInterval(() => {
    const logged = window.ytcfg?.get?.('LOGGED_IN');
    if (!net() || logged === undefined) return;
    clearInterval(wait);
    send({ logged: !!logged, premium: window.ytcfg.get('IS_SUBSCRIBER') ?? null });
  }, 250);
})();
