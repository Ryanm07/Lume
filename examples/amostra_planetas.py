"""Repete o sorteio da revisão. Passe uma pasta já restrita a músicas, sem gravações de voz.
Com --conferir, requer cargo build --release --example assinatura. Não grava nos arquivos.
"""
from pathlib import Path
import argparse
import random
import re
import statistics
import subprocess


def draw(folder):
    files = sorted(folder.rglob('*.mp3'), key=lambda p: (p.name, str(p)))
    # Descarta efeitos curtos e cópias numeradas. Se há duas edições, fica a original.
    stems = {p.stem for p in files}
    files = [p for p in files if p.stat().st_size > 800000
             and not re.search(r'\(\d\)$', p.stem)
             and (' - Adapted ' not in p.stem or p.stem.split(' - Adapted ')[0] not in stems)]
    random.Random(13027).shuffle(files)
    return files[16:], files[:16]


def nearest(files):
    lines = subprocess.check_output(['target/release/examples/assinatura.exe', *files]).decode().splitlines()
    features = []
    ids = set()
    for line in lines:
        fields = dict(re.findall(r'(\w+): ([-.0-9e]+)', line.split('Some(')[1]))
        ids.add(fields.pop('id'))
        features.append(list(map(float, fields.values())))
    assert len(ids) == len(files), "Retire duplicatas antes de comparar."
    scales = [statistics.pstdev(col) or 1 for col in zip(*features)]
    d = [[sum(((a-b)/scale)**2 for a,b,scale in zip(x,y,scales))
          for y in features] for x in features]
    best = float('inf')
    selected = []

    # Cada par soma uma parcela não negativa. É seguro excluir ramos cujo
    # custo parcial já excede o menor custo total encontrado.
    def search(group, candidates, cost):
        nonlocal best, selected
        if len(group) == 6:
            if cost < best:
                best, selected = cost, group
            return
        for i, track in enumerate(candidates):
            if len(candidates)-i < 6-len(group):
                break
            score = cost + sum(d[track][j] for j in group)
            if score >= best:
                continue
            chosen = group + [track]
            left = [k for k in candidates[i+1:] if score + sum(d[k][j] for j in chosen) < best]
            search(chosen, left, score)

    search([], list(range(len(files))), 0.)
    return [files[i] for i in selected]


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('pasta', type=Path)
    parser.add_argument('--conferir', action='store_true')
    args = parser.parse_args()
    train, test = draw(args.pasta)
    if args.conferir:
        print('Sorteio', *test, 'Mais próximas', *nearest(train+test), sep='\n')
    else:
        print('Calibração', *train, sep='\n')
