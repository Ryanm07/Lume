"""Integração com áudio próprio. Execute após compilar o binário com roteiro."""
import json
from pathlib import Path
import subprocess
import tempfile

root = Path(tempfile.mkdtemp(dir="target")).absolute()
(root / "preferencias.json").write_text(json.dumps(dict(welcomed=True, lang="pt-BR", normalize=False,
                                                        effects=1, other_players=False, online_covers=False)))
source = next(Path("entrega/faixas").glob("3*.wav"))
for name, seconds, opts in [("ref.wav", 9, []), ("low.mp3", 9, ["-b:a", "96k"]),
                            ("high.flac", 9, ["-ar", "48000"]), ("edit.wav", 8, [])]:
    p = root / name
    subprocess.run(["ffmpeg", "-v", "error", "-i", source, "-t", str(seconds), *opts, p], check=True)
    subprocess.run(["target/release/Lume.exe", "--mudo", "--perfil", root, "--roteiro", "espera:6.8", p],
                   creationflags=subprocess.CREATE_NO_WINDOW, check=True, timeout=25)
store = root / "planetas"
rows = [json.loads(f.read_text()) for f in (store / "analise-v2").glob("*.json")]
sounds = {Path(r["stamp"]["path"]).stem: r["sound"] for r in rows}
assert sounds["ref"] == sounds["low"] == sounds["high"]
assert sounds["ref"]["id"] != sounds["edit"]["id"]
assert sounds["ref"]["id"] == sounds["edit"]["family"]
times = sorted(json.loads(p.read_text())["heard"] for p in store.glob("*.json"))
assert len(times) == 2 and 5 < times[0] < 8 and 18 < times[1] < 23, times
print("OK", times)
