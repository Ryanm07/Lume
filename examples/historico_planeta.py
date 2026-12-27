"""Após cargo build --release --features roteiro, testa só uma instância muda por vez."""
import json
from pathlib import Path
import re
import subprocess
import tempfile
import wave

exe = Path("target/release/Lume.exe").resolve()
root = Path(tempfile.mkdtemp(prefix="escuta-", dir=Path("target").resolve()))
prefs = root / "preferencias.json"
prefs.write_text(json.dumps(dict(welcomed=True, lang="pt-BR", tray=True, normalize=False,
                                 effects=1, other_players=False, online_covers=False)))
store = root / "planetas"
a, b = root / "a.wav", root / "b.wav"


def sound(p, n):
    with wave.open(str(p), "wb") as f:
        f.setparams((1, 2, 16000, 0, "NONE", ""))
        f.writeframes(bytes([0, n, 0, 0]) * 48000)


def play(steps, *files):
    p = subprocess.run([exe, "--mudo", "--perfil", root, "--roteiro", steps, *files],
                       capture_output=True, creationflags=subprocess.CREATE_NO_WINDOW, timeout=25)
    log = p.stderr.decode(errors="replace")
    assert p.returncode == 0, log
    print(steps, flush=True)
    return log


def heard():
    return sorted(json.loads(p.read_text())["heard"] for p in store.glob("*.json"))


sound(a, 1)
sound(b, 2)
# A tela Planeta nunca é aberta. Cada faixa dura 6 s e exige 3,9 s de escuta.
log = play("espera:0.8;tecla:ctrl+ArrowRight;espera:4.6;estado:pulo", a, b)
assert 'faixa=Some("b")' in log, log
assert len(heard()) == 1 and 4 < heard()[0] < 5.6, heard()
old = heard()[0]
cache = store / "analise-v2"
stamps = {p: p.stat().st_mtime_ns for p in cache.glob("*.json")}
assert len(stamps) == 2, stamps
log = play("espera:0.45;fechar;espera:0.35;estado:inicio;espera:3.8;estado:fim", b)
assert re.search(r"fim: .*tocando=true .* n=0\b", log), log
assert len(heard()) == 1 and 4 < heard()[0] - old < 5.6, heard()
assert all(p.stat().st_mtime_ns == t for p, t in stamps.items())
old = heard()[0]
log = play("espera:0.4;tecla:ctrl+M;espera:4.3;medida", b)
assert "430.0" in log or "400.0" in log, log
assert 4 < heard()[0] - old < 5.6, heard()
old = heard()
play("espera:0.4;planeta:2,1;pronto;espera:4.1", b)
assert heard() == old
sound(b, 3)
play("espera:4.7", b)
assert len(heard()) == 2 and heard()[1] == old[0], heard()
assert any(p.stat().st_mtime_ns != t for p, t in stamps.items())
print("OK", heard())
