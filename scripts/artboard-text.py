#!/usr/bin/env python3
"""Cari teks tombol, label, judul, dan bantuan di artboard yang tidak ada di kode.

    python3 scripts/artboard-text.py KD-S1 KD-Q3     (tanpa argumen: semua KD-*)

Ini saringan awal, bukan bukti kesesuaian: data contoh dan kalimat yang memang
berbeda ikut muncul, dan tata letak serta alur tidak diperiksa. Setelah ini
bandingkan gambar aplikasi dan artboard berdampingan (development-pattern.md §4).
"""
import sys
import re,glob,html,os
from html.parser import HTMLParser
src=''
for r in ('src', 'src-tauri/src'):
    for d,_,fs in os.walk(r):
        for f in fs:
            if f.endswith(('.vue','.ts','.rs')) and '.test.' not in f: src+=open(os.path.join(d,f)).read()+'\n'
low=re.sub(r'\s+',' ',html.unescape(src)).lower()
class P(HTMLParser):
    def __init__(s): super().__init__(convert_charrefs=True); s.st=[]; s.out=[]; s.skip=0
    def handle_starttag(s,t,a):
        a=dict(a)
        for k in ('aria-label','placeholder','title'):
            if a.get(k): s.out.append((k,a[k]))
        if t in('input','br','path','rect','circle','ellipse','link','meta','line'):return
        c=a.get('class') or ''
        s.st.append((t,c,[]))
    def handle_endtag(s,t):
        while s.st:
            tt,c,b=s.st.pop()
            if tt==t:
                x=re.sub(r'\s+',' ',''.join(b)).strip()
                if x and (t in('button','label','th','h1','h2','h3','option','legend','summary') or 'k-help' in c or 'kd-tag' in c): s.out.append((t,x))
                break
    def handle_data(s,d):
        if s.st and s.st[-1][0] not in('style','script'): s.st[-1][2].append(d)
for f in ([f'docs/design/artboards/{i}.html' for i in sys.argv[1:]] or sorted(glob.glob('docs/design/artboards/KD-*.html'))):
    h=open(f).read(); i=h.find('step-scr'); h=h[i-12:] if i>0 else h; j=h.rfind('step-f'); h=h[:j] if j>0 else h
    p=P(); p.feed(h); miss=[];seen=set();n=0
    for k,x in p.out:
        x=x.strip(' …:.'); 
        if len(x)<3 or x in seen or not re.search('[A-Za-z]{3}',x): continue
        seen.add(x); n+=1
        if x.lower() in low: continue
        ws=[w for w in re.split(r'\d[\d.,]*|·',x.lower()) if len(w.strip())>3]
        if ws and all(w.strip() in low for w in ws): continue
        miss.append(f'{k}:{x[:90]}')
    print(f"{os.path.basename(f)[:-5]} {n-len(miss)}/{n} | "+' ¦ '.join(miss))
