"""Integração do mapa. Requer o build com roteiro e as cinco faixas de teste."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import tempfile

root = Path(tempfile.mkdtemp(dir="target")).resolve()
exe = Path("target/release/Lume.exe").resolve()
tracks = root / "originais"
tracks.mkdir()
files = []
for path in sorted(Path("entrega/faixas").glob("*.wav")):
    files.append(Path(shutil.copy(path, tracks)))
assert len(files) == 5
prefs = dict(welcomed=True, lang="pt-BR", effects=1, other_players=False, online_covers=False,
             normalize=False, tube=False, folders=[str(tracks)], decided={str(f): "Music" for f in files})
(root / "preferencias.json").write_text(json.dumps(prefs), encoding="utf8")


def run(script):
    p = subprocess.run([exe, "--mudo", "--perfil", root, "--roteiro", "tamanho:860,580;" + script],
                       capture_output=True, creationflags=subprocess.CREATE_NO_WINDOW, timeout=35,
                       env=dict(os.environ, LUME_TESTE_FOTOS="1"))
    log = p.stderr.decode(errors="replace")
    assert p.returncode == 0, log
    for line in log.splitlines():
        if line.startswith("map n"):
            print(line, flush=True)
    return log


print(root, flush=True)
log = run("pagina:galaxia;espera:1.8;mapastatus;clique:821,37;espera:0.5;tecla:ctrl+F;texto:cedro;"
          "espera:0.15;mapastatus;tecla:Enter;espera:4;mapastatus;estado:tocou;tecla:Escape;mapastatus")
assert "scan=5/5 failed=0" in log and 'filtered=1 selected=Some("Cedro")' in log
assert "tocando=true" in log and "page=Now" in log and "page=Galaxy" in log.split("page=Now")[-1]
assert list((root / "fotos").glob("*.png"))
cache = root / "planetas" / "analise-v2"
before = {p: p.stat().st_mtime_ns for p in cache.glob("*.json")}
assert len(before) == 5
assert "scan=5/5 failed=0" in run("pagina:galaxia;espera:0.8;mapastatus")
assert all(p.stat().st_mtime_ns == t for p, t in before.items())

# A pasta inteira fica fora do ar. Nenhum arquivo do usuário é movido.
detached = root / "desconectado"
tracks.rename(detached)
assert "scan=5/5 failed=5" in run("pagina:galaxia;espera:0.9;mapastatus")
detached.rename(tracks)
files[1].write_bytes(b"?" * 100000)
assert "scan=5/5 failed=1" in run("pagina:galaxia;espera:0.9;mapastatus")
shutil.copyfile(Path("entrega/faixas") / files[1].name, files[1])
assert "scan=5/5 failed=0" in run("pagina:galaxia;espera:0.9;mapastatus")

log = run("mapa:700;espera:0.25;clique:490,35;mapastatus;clique:550,35;mapastatus;clique:410,35;mapastatus;"
          "tecla:ArrowRight;tecla:Plus;espera:0.12;mapastatus;clique:709,444;espera:4;mapastatus;"
          "tecla:ctrl+ArrowRight;espera:0.2;mapastatus;tecla:ctrl+ArrowLeft;espera:0.2;mapastatus")
assert all(f"filtered={n} " in log for n in (467, 233, 700))
assert "zoom=1.716" in log and "queue=1/25" in log and "queue=0/25" in log.split("queue=1/25")[-1]
log = run("mapa:0;espera:0.2;mapastatus;mapa:1,10;espera:0.3;mapastatus;clique:430,242;clique:430,242;espera:4;mapastatus")
assert "map n=0 " in log and "map n=1 " in log and "page=Now" in log
print("OK")
