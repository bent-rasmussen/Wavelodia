"""Counts what formats hold that is not made use of: samples in stereo, and how far the notes of ProTracker MODs are from equal
temperament. Usage: count_formats.py FOLDER..."""
import sys,os,struct,math,collections
P=[856,808,762,720,678,640,604,570,538,508,480,453,428,404,381,360,339,320,302,285,269,254,240,226,214,202,190,180,170,160,151,143,135,127,120,113]
# best common shift, then the error of each note
c=[1200*math.log2(428/p)-100*(i-12) for i,p in enumerate(P)]
m=sorted(c)[18]; print('cents off equal temperament:',[round(x-m,1) for x in c])
def pairs(d): return [c[i+d]-c[i] for i in range(len(P)-d)]
for d,n in ((3,'minor third'),(4,'major third'),(7,'fifth'),(12,'octave')): e=pairs(d); print(n,'worst',round(max(e,key=abs),1),'mean',round(sum(map(abs,e))/len(e),1))
IDX={p:i for i,p in enumerate(P)}; roots=sys.argv[1:]; n=collections.Counter(); st=collections.Counter(); smp=collections.Counter(); names=[]
used=collections.Counter()
for r in roots:
  for dp,_,fs in os.walk(r):
    for f in fs:
      e=f.lower().rsplit('.',1)[-1]
      if e not in('it','xm','s3m','mod') : continue
      try: b=open(os.path.join(dp,f),'rb').read()
      except OSError: continue
      s=t=0
      try:
        if b[:4]==b'IMPM':
          k='IT'; o,i,sm,pa=struct.unpack_from('<4H',b,32)
          for q in range(sm):
            a=struct.unpack_from('<I',b,192+o+4*i+4*q)[0]
            if b[a:a+4]==b'IMPS' and b[a+18]&1: t+=1; s+=(b[a+18]&4)>0
        elif b[44:48]==b'SCRM':
          k='S3M'; o,i,pa=struct.unpack_from('<3H',b,32)
          for q in range(i):
            a=struct.unpack_from('<H',b,96+o+2*q)[0]*16
            if b[a]==1: t+=1; s+=(b[a+31]&2)>0
        elif b[:17]==b'Extended Module: ':
          k='XM'; hs=struct.unpack_from('<I',b,60)[0]; pa,ins=struct.unpack_from('<2H',b,70); a=60+hs
          for _ in range(pa):
            l=struct.unpack_from('<I',b,a)[0]; z=struct.unpack_from('<H',b,a+7)[0]; a+=l+z
          for _ in range(ins):
            l=struct.unpack_from('<I',b,a)[0]; ns=struct.unpack_from('<H',b,a+27)[0]; h=a; a+=l; L=0
            for q in range(ns):
              z=struct.unpack_from('<I',b,a+40*q)[0]; L+=z
              if z: t+=1; s+=(b[a+40*q+14]&0x20)>0
            a+=40*ns+L
        elif b[1080:1084] in(b'M.K.',b'M!K!',b'FLT4',b'N.T.'):
          k='MOD'; pat=max(b[952:1080])+1
          for q in range(pat*256):
            a=1084+4*q
            if a+4>len(b): break
            p=(b[a]&15)<<8|b[a+1]
            if p in IDX: used[IDX[p]]+=1
        else: continue
      except (struct.error,IndexError): 
        n['damaged']+=1; continue
      n[k]+=1; smp[k]+=t
      if s: st[k]+=1; names.append((s,t,f))
      st[k+' samples']+=s
print(dict(n),'samples',dict(smp),'stereo',dict(st)); print(sorted(names,reverse=True)[:12])
T=sum(used.values()); print('notes in MODs',T); 
for lim in (2,3,5): print('more than',lim,'cents off:',round(100*sum(v for i,v in used.items() if abs(c[i]-m)>lim)/max(T,1),1),'%')
