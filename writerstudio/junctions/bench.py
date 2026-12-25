"""Round-pen comparison on a 1.30 mm junction. Coordinates are in mm."""
import math
import numpy as np

def paths(d, w, mode):
    r=d/2
    R=max(r-w*.48,min(.75*r,.38*w))
    turns=math.ceil(R/(.82*w))
    steps=max(16, math.ceil(math.pi*math.sqrt(max(1,R/(2*min(.01,.04*w))))))
    def ring(scale, i):
        theta=i*math.tau/steps
        return (scale*R*math.cos(theta),scale*R*math.sin(theta))
    spiral=[ring(i/(turns*steps), i) for i in range(0,turns*steps+1)]
    outer=[ring(1,i) for i in range(0,steps+1)]
    if mode=='ring':return outer
    if mode=='coil':return spiral
    if mode=='rim':return spiral+outer[1:]
    if mode=='inside':return [(0.,0.)]+[ring(n/turns,i) for n in range(1,turns+1) for i in range(steps+1)]
    return [(-.1,0.),(.1,0.)]

def cover(lines, w, span=1., n=201):
    y,x=np.mgrid[-span:span:complex(0,n),-span:span:complex(0,n)]
    mask=np.zeros(x.shape,dtype=bool)
    for line in lines:
        for (u,v),(a,b) in zip(line,line[1:]):
            dx,dy=a-u,b-v
            if (abs(dx)+abs(dy))<1e-10:continue
            t=np.clip(((x-u)*dx+(y-v)*dy)/(dx*dx+dy*dy),0,1)
            mask|=(x-u-t*dx)**2+(y-v-t*dy)**2 <= (w/2+.000001)**2
    return mask

if __name__=='__main__':
    y,x=np.mgrid[-1:1:201j,-1:1:201j]
    ideal=(x*x+y*y<=.65**2)
    for w in (.15,.25,.35,.5,.7,1.0):
        cross=(abs(x)<=w/2+1e-6)|(abs(y)<=w/2+1e-6)
        for mode in ('old','ring','coil','inside','rim'):
            p=paths(1.3,w,mode)
            ink=cover([p],w)
            new=(ink&~cross).sum()
            print(w,mode,"disk %",round(100*(ink&ideal).sum()/ideal.sum(),2),
                  "F1",round(200*(ink&ideal).sum()/(ink.sum()+ideal.sum()),2),
                  "added mm²",round(new/10000,3),"points",len(p),"mm",round(sum(math.dist(a,b) for a,b in zip(p,p[1:])),2))
