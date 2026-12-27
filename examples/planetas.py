"""Cinco estudos originais para o protótipo. Execute na raiz com py -3 examples/planetas.py."""
from pathlib import Path
import wave
import numpy as np

R = 44100
out = Path("entrega/faixas")
out.mkdir(exist_ok=True, parents=True)
rng = np.random.default_rng(130)
sin = np.sin

def voice(start, duration, key, amp, kind, pan=0):
    i = int(start*beat*R)
    t = np.arange(int(duration*beat*R))/R
    x = 2*np.pi*t*440*2**((key-69)/12)
    u = t/(duration*beat)
    if kind == 'air':
        y = (sin(x)+.38*sin(2*x+sin(t*2))+.17*sin(3.004*x))*np.sin(np.pi*u)**1.6
    elif kind == 'glass':
        y = (sin(x)+.35*sin(2.01*x)+.14*sin(4.04*x))*np.exp(-3*u)*(1-np.exp(-60*t))
    elif kind == 'wire':
        y = sum(sin(x*k*(1+.00006*k*k)) * np.exp(-(2+k*.85)*u)/k**.85 for k in range(1,12))
        y += .09*rng.standard_normal(len(t))*np.exp(-t*110)
    elif kind == 'dark':
        y = (sin(x)+sin(1.013*x)+.36*sin(1.5*x)+.19*sin(5*x+sin(t*3)))*np.sin(np.pi*u)**.8
    elif kind == 'drive':
        y = np.tanh(3*sin(x)+1.3*sin(2*x)+.65*sin(4*x+2*sin(11*t)))*np.exp(-1.6*u)
    elif kind == 'kick':
        y = sin(2*np.pi*(49*t+2.6*(1-np.exp(-38*t))))*np.exp(-9*t)
    elif kind == 'hat':
        y = np.diff(rng.standard_normal(len(t)+1))*.36*np.exp(-45*t)
    elif kind == 'clap':
        y = (rng.standard_normal(len(t))*.45+.34*sin(x))*np.exp(-19*t)
    else:
        y = (sin(x)+.46*sin(2*x)+.24*sin(3*x)+.13*sin(6*x))*np.exp(-2*u)
    y *= amp*np.minimum(1,t*480)*np.minimum(1,(duration*beat-t)*35)
    for c in range(2):
        a = mix[i:i+len(t),c]
        a += y[:len(a)]*(1+pan*(2*c-1))

for n,(name,bpm) in enumerate([('Mare de vidro',68),('Falha tectonica',142),('Cedro',94),('Umbra',54),('Sol de manga',123)]):
    beat = 60/bpm
    mix = np.zeros((R*32,2))
    for bar in range(int(32/beat/4)+1):
        b = bar*4
        j = bar%4
        if n == 0:
            for k,p in enumerate([(50,57,64,66),(47,54,62,69),(43,50,59,66),(45,52,59,62)][j]):
                voice(b+k*.13,5,p,.26,'air',(k-1.5)*.27)
            for t,p in zip([.25,1.75,2.5],[76-j*2,81 if j<2 else 74,73 if j==3 else 69]):
                voice(b+t,2.6,p,.12,'glass',.36-t*.25)
        elif n == 1:
            for k in range(4):
                voice(b+k,.77,35,1,'kick')
                if k%2: voice(b+k,.4,53,.53,'clap')
                for h in [.5,.75]:
                    voice(b+k+h,.23,60,.42 if h==.5 else .16,'hat',h-.65)
                voice(b+k+.23,.68,[29,32,28,25][j]+[0,0,12,7][k],.6,'drive')
            for t,p in zip([0,.75,1.5,2.5,3.25,3.75],[65,72,68,63,60+j,56]):
                voice(b+t,.29,p,.23,'drive',sin(t*3)*.45)
        elif n==2:
            chord=[(45,52,59,61,64),(42,52,57,61,66),(38,50,57,64,66),(40,52,56,59,64)][j]
            for k,l in enumerate([0,2,3,1,4,2,1,3]):
                voice(b+k*.5+(k%2)*.046,1.62,chord[l],.51 if l==0 else .33,'wire',(l-2)*.23)
            voice(b+1.55,1.7,chord[3]+12,.18,'wire',.28)
        elif n==3:
            voice(b,6,[33,32,29,28][j],.55,'dark')
            voice(b+.56,4.7,[52,53,48,47][j],.31,'dark',-.42)
            voice(b+2.4,3.5,58-j,.13,'glass',.5)
            voice(b+.2,1,30,.44,'kick')
        else:
            root=[48,53,50,55][j]
            for k in range(4):
                voice(b+k,.8,root-12+7*(k%2),.36,'pop')
                voice(b+k,.32,52,.38,'clap' if k%2 else 'kick')
                voice(b+k+.5,.23,52,.24,'hat')
                for p in [0,3 if j==2 else 4,7]:
                    voice(b+k+.52,.31,root+12+p,.16,'pop',-.48)
            for t,p in zip([0,.5,1.25,1.75,2.5,3,3.5],[16,19,24,21,14,19,12]):
                voice(b+t,.58,root+p-(j==2 and p==16),.36,'pop',.32)
    for lag,vol in [(beat*.75,.18),(.041,.17),(.073,.11),(beat*1.5,.09)]:
        d=int(lag*R)
        mix[d:] += vol*mix[:-d,::-1]
    mix[-2*R:] *= np.linspace(1,0,2*R)[:,None]
    mix = np.tanh(mix*(1.9 if n==1 else 1.15))
    with wave.open(str(out/f'{n+1} - {name}.wav'),'wb') as w:
        w.setparams((2,2,R,0,'NONE',''))
        w.writeframes((mix*29000).astype('<i2').tobytes())
