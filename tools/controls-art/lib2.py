import os, math, json, itertools
OUT = None
def init(out):
    global OUT, FONT, G, CAPS, GAP, SPACE, CAPDY
    OUT = out
    FONT = json.load(open(os.path.join(out, 'font/font.json')))
    G = FONT['glyphs']; CAPS = FONT['caps']; GAP = FONT['gap']; SPACE = FONT['space']; CAPDY = FONT['cap_dy']

# ---------- palette (palette.rs / controls.rs) ----------
ACCENT=(0.80,0.50,0.26); ACCENT_HI=(0.98,0.72,0.44); INK=(0.08,0.05,0.03); FACE=(0.20,0.12,0.06); WHITE=(0.93,0.93,0.89)
DIM=(0.40,0.31,0.24); BODY=(0.17,0.11,0.06); BODY_LOW=(0.09,0.06,0.03); WELL=(0.05,0.03,0.02); DEEP=(0.30,0.19,0.10); STICK_TOP=(0.90,0.62,0.36)
def mul(c,k): return tuple(v*k for v in c)
DEEPI=mul(ACCENT,0.7); HOLE=mul(ACCENT,0.18)
def css(c,a=1.0): return f"rgba({round(c[0]*255)},{round(c[1]*255)},{round(c[2]*255)},{a:g})"

class Svg:
    cnt=0
    def __init__(s): s.parts=[]; s.defs=[]
    def grad(s,top,bot,a=1.0):
        Svg.cnt+=1; i=f"g{Svg.cnt}"
        s.defs.append(f'<linearGradient id="{i}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{css(top,a)}"/><stop offset="1" stop-color="{css(bot,a)}"/></linearGradient>'); return f"url(#{i})"
    def fill(s,top,bot=None,a=1.0): return css(top,a) if bot is None or bot==top else s.grad(top,bot,a)
    def rect(s,r,c,a=1.0): s.parts.append(f'<rect x="{r[0]:.2f}" y="{r[1]:.2f}" width="{max(r[2],0):.2f}" height="{max(r[3],0):.2f}" fill="{css(c,a)}"/>')
    def rr(s,r,rad,top,bot=None,a=1.0): s.parts.append(f'<rect x="{r[0]:.2f}" y="{r[1]:.2f}" width="{r[2]:.2f}" height="{r[3]:.2f}" rx="{rad:.2f}" fill="{s.fill(top,bot,a)}"/>')
    def circ(s,c,r,col,a=1.0): s.parts.append(f'<circle cx="{c[0]:.2f}" cy="{c[1]:.2f}" r="{r:.2f}" fill="{css(col,a)}"/>')
    def poly(s,pts,top,bot=None,a=1.0): s.parts.append('<polygon points="'+' '.join(f'{x:.2f},{y:.2f}' for x,y in pts)+f'" fill="{s.fill(top,bot,a)}"/>')
    def frame(s,r,c,t): s.parts.append(f'<rect x="{r[0]+t/2:.2f}" y="{r[1]+t/2:.2f}" width="{r[2]-t:.2f}" height="{r[3]-t:.2f}" fill="none" stroke="{css(c)}" stroke-width="{t}"/>')
    def img(s,href,x,y,w,h): s.parts.append(f'<image href="{href}" x="{x:.2f}" y="{y:.2f}" width="{w:.2f}" height="{h:.2f}" preserveAspectRatio="none"/>')
    def raw(s,t): s.parts.append(t)
    def svg(s,vb,w,h,style=''): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" width="{w}" height="{h}" style="{style}"><defs>{"".join(s.defs)}</defs>{"".join(s.parts)}</svg>'

# ---------- text in the game font (atlas cut from the game's own labels) ----------
def tw(text,size=12.0):
    k=size/12; w=0; prev=False
    for ch in text:
        if ch==' ': w+=SPACE/2*k; prev=False; continue
        if prev: w+=GAP/2*k
        if ch in G: w+=G[ch][1]/2*k
        elif ch in CAPS: w+=CAPS[ch][1]/2*size/CAPS[ch][3]
        elif ch=='+': w+=5*k
        elif ch=='Z': w+=4.2*k
        prev=True
    return w
def text(s,t,x,cy,size=12.0,accent=False):
    k=size/12; prev=False; col=ACCENT_HI if accent else WHITE
    for ch in t:
        if ch==' ': x+=SPACE/2*k; prev=False; continue
        if prev: x+=GAP/2*k
        if ch in G:
            fn,w,h=G[ch]; s.img(('font/a_' if accent else 'font/')+fn,x,cy-h/4*k,w/2*k,h/2*k); x+=w/2*k
        elif ch in CAPS:
            fn,w,h,ns=CAPS[ch]; q=size/ns; s.img('font/'+fn,x,cy+CAPDY/2*k-h/4*q,w/2*q,h/2*q); x+=w/2*q
        elif ch=='+':
            c=(x+2.5*k,cy); s.rect([c[0]-2*k,c[1]-0.45*k,4*k,0.9*k],col); s.rect([c[0]-0.45*k,c[1]-2*k,0.9*k,4*k],col); x+=5*k
        elif ch=='Z':  # no Z among the captured glyphs: drawn here (the port's Label has it)
            h=4.6*k; w=3.6*k; y0=cy+CAPDY/2*k-h/2; s.rect([x,y0,w,0.9*k],col); s.rect([x,y0+h-0.9*k,w,0.9*k],col)
            s.poly([(x+w-1.0*k,y0+0.9*k),(x+w,y0+0.9*k),(x+1.0*k,y0+h-0.9*k),(x,y0+h-0.9*k)],col); x+=w
        prev=True
    return x

# ---------- prompts (actions.rs / controls.rs primitives) ----------
PROMPT=13.0
def keycap(s,label,r,size=None):
    s.rr(r,2.5,ACCENT_HI,ACCENT); s.rr([r[0]+1,r[1]+1,r[2]-2,r[3]-2.5],1.8,FACE,INK)
    size=size or (12.0 if len(label)==1 else 10.0); w=tw(label,size); text(s,label,r[0]+(r[2]-w)/2,r[1]+r[3]/2-0.5,size,True)
def key_w(label): return max(tw(label,12.0 if len(label)==1 else 10.0)+6,PROMPT)
def disc(s,c,r=PROMPT/2): s.circ(c,r,ACCENT_HI); s.circ(c,r-1.2,INK)
def ps_shape(s,kind,c,k=1.0,col=ACCENT_HI,inner=INK):
    if kind=='cross':
        for ang in (45,-45):
            a=math.radians(ang); L=2.6*k; T=0.55*k; dx,dy=math.cos(a),math.sin(a); nx,ny=-dy,dx
            s.poly([(c[0]-dx*L-nx*T,c[1]-dy*L-ny*T),(c[0]+dx*L-nx*T,c[1]+dy*L-ny*T),(c[0]+dx*L+nx*T,c[1]+dy*L+ny*T),(c[0]-dx*L+nx*T,c[1]-dy*L+ny*T)],col)
    elif kind=='circle': s.circ(c,2.6*k,col); s.circ(c,1.75*k,inner)
    elif kind=='square': f=[c[0]-2.3*k,c[1]-2.3*k,4.6*k,4.6*k]; s.rect(f,col); s.rect([f[0]+0.9*k,f[1]+0.9*k,f[2]-1.8*k,f[3]-1.8*k],inner)
    elif kind=='triangle':
        s.poly([(c[0],c[1]-2.9*k),(c[0]+2.8*k,c[1]+2.0*k),(c[0]-2.8*k,c[1]+2.0*k)],col)
        s.poly([(c[0],c[1]-1.1*k),(c[0]+1.25*k,c[1]+1.15*k),(c[0]-1.25*k,c[1]+1.15*k)],inner)
def view_sym(s,c,k=1.0):
    for dx,dy in [(-1.3,-1.3),(1.3,1.3)]:
        f=[c[0]+(dx-2)*k,c[1]+(dy-1.6)*k,4*k,3.2*k]; s.rect(f,INK); s.frame(f,ACCENT_HI,0.8*k)
def menu_sym(s,c,k=1.0):
    for dy in [-1.6,0,1.6]: s.rect([c[0]-2.4*k,c[1]+(dy-0.4)*k,4.8*k,0.8*k],ACCENT_HI)
def create_sym(s,c,k=1.0):  # PS Create: three short rays
    for ang in (-50,-90,-130):
        a=math.radians(ang); base=(c[0],c[1]+1.8*k)
        p=(base[0]+math.cos(a)*0.7*k,base[1]+math.sin(a)*0.7*k); q=(base[0]+math.cos(a)*3.6*k,base[1]+math.sin(a)*3.6*k)
        nx,ny=-math.sin(a)*0.42*k,math.cos(a)*0.42*k; s.poly([(p[0]+nx,p[1]+ny),(q[0]+nx,q[1]+ny),(q[0]-nx,q[1]-ny),(p[0]-nx,p[1]-ny)],ACCENT_HI)
def minus_sym(s,c,k=1.0): s.rect([c[0]-2.4*k,c[1]-0.5*k,4.8*k,1.0*k],ACCENT_HI)
def plus_sym(s,c,k=1.0): minus_sym(s,c,k); s.rect([c[0]-0.5*k,c[1]-2.4*k,1.0*k,4.8*k],ACCENT_HI)
FACE_LET={'A':'fA','B':'fB','X':'fX','Y':'fY'}
PS_OF={'A':'cross','B':'circle','X':'square','Y':'triangle'}
def face_prompt(s,dev,act,c):
    """act = our action slot (SDL button A/B/X/Y); drawn for the device."""
    disc(s,c)
    if dev=='ps5': ps_shape(s,PS_OF[act],c,1.0)
    else:
        fn,w,h,ns=CAPS[FACE_LET[act]]; s.img('font/'+fn,c[0]-w/4,c[1]-0.3-h/4,w/2,h/2)
SYS={('ps5','view'):create_sym,('ps5','menu'):menu_sym,('switch','view'):minus_sym,('switch','menu'):plus_sym}
def sys_prompt(s,dev,which,c):
    disc(s,c); SYS.get((dev,which),view_sym if which=='view' else menu_sym)(s,c)
PILLS={'xbox':{'LB':'LB','RB':'RB','LT':'LT','RT':'RT'},'deck':{'LB':'L1','RB':'R1','LT':'L2','RT':'R2'},
       'ps5':{'LB':'L1','RB':'R1','LT':'L2','RT':'R2'},'switch':{'LB':'L','RB':'R','LT':'ZL','RT':'ZR'}}
def pill(s,label,c,w=20,h=12): keycap(s,label,[c[0]-w/2,c[1]-h/2,w,h],10.0)
def stick_prompt(s,side,c):
    r=PROMPT/2+0.5; s.circ(c,r,ACCENT_HI); s.circ(c,r-1.2,INK); s.circ(c,r-2.4,ACCENT); s.circ(c,r-3.2,INK)
    fn,w,h,ns=CAPS[side]; q=9/ns; s.img('font/'+fn,c[0]-w/4*q,c[1]-h/4*q,w/2*q,h/2*q)
def dpad(s,c,r,arms):
    t=r*0.66; s.rr([c[0]-r,c[1]-t/2,2*r,t],1.2,DIM); s.rr([c[0]-t/2,c[1]-r,t,2*r],1.2,DIM); arm=r-t/2+0.3
    rects=[[c[0]-t/2,c[1]-r,t,arm],[c[0]-t/2,c[1]+t/2-0.3,t,arm],[c[0]-r,c[1]-t/2,arm,t],[c[0]+t/2-0.3,c[1]-t/2,arm,t]]
    for on,q in zip(arms,rects):
        if on: s.rr(q,1.0,ACCENT_HI)
    s.rect([c[0]-t/2,c[1]-t/2,t,t],ACCENT_HI if all(arms) else DIM)
def stick(s,c,r): s.circ(c,r,ACCENT_HI); s.circ(c,r*0.84,INK); s.circ(c,r*0.68,ACCENT); s.circ(c,r*0.5,STICK_TOP)
def mouse(s,r,lit):
    mx,my,mw,mh=r; rad=mw*0.45; split=mh*0.4
    s.rr(r,rad,ACCENT_HI,ACCENT); s.rr([mx+1,my+1,mw-2,mh-2],rad-1,BODY,INK)
    half=mw/2-2.5
    for b,x in (('L',mx+2),('R',mx+mw/2+0.5)):
        if lit is None or lit==b: s.rr([x,my+2,half,split-2.5],max(rad-2,1),ACCENT,ACCENT,0.55)
    s.rect([mx+1,my+split,mw-2,0.8],ACCENT_HI); s.rect([mx+mw/2-0.4,my+1,0.8,split],ACCENT_HI)
    ww=max(mw*0.16,1.8); s.rr([mx+mw/2-ww/2,my+split*0.25,ww,split*0.5],ww/2,DIM)
def mouse_prompt(s,c,b):
    if b=='W':
        mouse(s,[c[0]-6,c[1]-8.5,12,17],'-'); s.rr([c[0]-1.1,c[1]-7.3,2.2,4.6],1.1,ACCENT_HI)
        for tip,d in ((c[1]-10.5,1),(c[1]+10.5,-1)): s.poly([(c[0]+9,tip),(c[0]+6.5,tip+3*d),(c[0]+11.5,tip+3*d)],ACCENT_HI)
        return
    mouse(s,[c[0]-6,c[1]-8.5,12,17],'M' if b=='M' else b)
    if b=='M':
        for tip,d in ((c[0]-10,1),(c[0]+10,-1)): s.poly([(tip,c[1]),(tip+3*d,c[1]-2.5),(tip+3*d,c[1]+2.5)],ACCENT_HI)

# ---------- geometry ----------
def smooth(pts,n):
    m=len(pts); out=[]
    for i in range(m):
        p0,p1,p2,p3=pts[i-1],pts[i],pts[(i+1)%m],pts[(i+2)%m]
        for j in range(n):
            t=j/n; t2,t3=t*t,t*t*t
            f=lambda a,b,c,d:0.5*(2*b+(c-a)*t+(2*a-5*b+4*c-d)*t2+(3*b-a-3*c+d)*t3)
            out.append((f(p0[0],p1[0],p2[0],p3[0]),f(p0[1],p1[1],p2[1],p3[1])))
    return out
def grow(pts,d):
    m=len(pts); area=sum(pts[i][0]*pts[(i+1)%m][1]-pts[(i+1)%m][0]*pts[i][1] for i in range(m)); out=1 if area>0 else -1; res=[]
    for i in range(m):
        a,b,c=pts[i-1],pts[i],pts[(i+1)%m]
        def nrm(p,q):
            dx,dy=q[0]-p[0],q[1]-p[1]; l=max(math.hypot(dx,dy),1e-4); return (dy/l*out,-dx/l*out)
        n1,n2=nrm(a,b),nrm(b,c); nx,ny=n1[0]+n2[0],n1[1]+n2[1]; l=max(math.hypot(nx,ny),1e-4); cs=max(l/2,0.5)
        res.append((b[0]+nx/l*d/cs,b[1]+ny/l*d/cs))
    return res
def mirror_half(right):
    pts=list(right); pts.append((0.0,right[-1][1])); pts+=[(-x,y) for x,y in reversed(right[1:])]; return pts
XBOX_HALF=[(0,-27),(22,-28),(40,-32),(54,-29),(63,-19),(70,-2),(76,20),(78,38),(72,48),(60,49),(48,38),(36,25),(20,21)]
PS_HALF=[(0,-29),(22,-30),(40,-32),(56,-30),(66,-20),(72,-4),(78,16),(82,38),(80,52),(70,58),(58,55),(48,43),(38,31),(22,27)]
NS_HALF=[(0,-26),(22,-27),(40,-30),(55,-27),(65,-16),(72,0),(77,20),(78,38),(71,49),(59,50),(47,39),(35,27),(20,23)]
class Dev:
    def __init__(s,cx,cy,k): s.cx,s.cy,s.k=cx,cy,k; s.trig=[]; s.bump=[]
    def T(s,p): return (s.cx+p[0]*s.k, s.cy+p[1]*s.k)
def body_pad(s,d,half,bumper_x,trigger_x):
    k=d.k
    for side in (-1,1):
        x0,x1=trigger_x; tx=x0 if side>0 else -x1
        X,Y=d.T((tx,-45.0)); s.rr([X,Y,(x1-x0)*k,12*k],4*k,ACCENT,DEEP)
    for side in (-1,1):
        a,b=bumper_x
        bump=[(a,-30),(a+14,-37),(b-9,-35),(b,-26),(b-4,-24),(b-12,-30),(a+14,-32),(a,-27)]
        s.poly([d.T((x*side,y)) for x,y in bump],ACCENT_HI,ACCENT)
    o=[d.T(p) for p in smooth(mirror_half(half),5)]; s.poly(grow(o,1.6),ACCENT_HI,ACCENT); s.poly(o,BODY,BODY_LOW)

# Each drawing returns its targets: key -> path from the button outward (panel points); the
# first point is the button's edge (a dot is drawn there), the last is where the routed line starts.
def xbox(s,cx,cy):
    d=Dev(cx,cy,0.95); body_pad(s,d,XBOX_HALF,(26,64),(34,54)); k=d.k; T=d.T
    for p in [(-40,-9),(20,12)]: s.circ(T(p),11*k,WELL); stick(s,T(p),8.5*k)
    s.circ(T((-20,12)),10.5*k,WELL); dpad(s,T((-20,12)),8*k,[True]*4)
    for (x,y,c) in [(40,-19,(0.95,0.80,0.25)),(49,-9,(0.90,0.30,0.25)),(40,1,(0.40,0.80,0.30)),(31,-9,(0.30,0.55,0.95))]:
        s.circ(T((x,y)),5.4*k,c); s.circ(T((x,y)),4.2*k,INK); s.circ(T((x,y)),2.4*k,c,0.6)
    s.circ(T((0,-17)),6.5*k,ACCENT_HI); s.circ(T((0,-17)),5*k,DEEP); s.circ(T((0,-17)),2.6*k,ACCENT_HI)
    for x,v in ((-12,True),(12,False)):
        c=T((x,-5)); s.circ(c,3.6*k,DIM); s.circ(c,2.8*k,INK); (view_sym if v else menu_sym)(s,c,0.55)
    return {'LT':[T((-54,-39))],'LB':[T((-63,-27))],'LS':[T((-51,-9))],'DP':[T((-30.5,12))],'VIEW':T((-12,-8.6)),
            'RT':[T((54,-39))],'Y':[T((45.4,-19))],'B':[T((54.4,-9))],'A':[T((45.4,1))],'X':[T((33,-4.2)),T((33,28))]}
def ps5(s,cx,cy):
    d=Dev(cx,cy,0.95); body_pad(s,d,PS_HALF,(32,66),(36,56)); k=d.k; T=d.T
    X,Y=T((-22,-28)); s.rr([X,Y,44*k,24*k],3*k,DIM); s.rr([X+0.8,Y+0.8,44*k-1.6,24*k-1.6],2.4*k,INK,WELL)
    s.circ(T((-44,-8)),10.5*k,WELL); dpad(s,T((-44,-8)),8*k,[True]*4)
    for p in [(-20,15),(20,15)]: s.circ(T(p),10.5*k,WELL); stick(s,T(p),8.2*k)
    for (x,y,kind) in [(44,-17,'triangle'),(53,-8,'circle'),(44,1,'cross'),(35,-8,'square')]:
        c=T((x,y)); s.circ(c,4.4*k,ACCENT_HI); s.circ(c,3.5*k,INK); ps_shape(s,kind,c,0.62*k)
    for x in (-27,27):  # Create / Options: small upright pills
        c=T((x,-24)); s.rr([c[0]-1.6*k,c[1]-3.2*k,3.2*k,6.4*k],1.4*k,ACCENT_HI)
    s.circ(T((0,8)),3.0*k,DIM); s.circ(T((0,8)),2.2*k,INK); X,Y=T((-3,14)); s.rr([X,Y,6*k,1.6*k],0.8*k,DIM)
    return {'LT':[T((-56,-39))],'LB':[T((-65,-27))],'DP':[T((-54.5,-8))],'LS':[T((-30.5,15))],'VIEW':T((-27,-27.2)),
            'RT':[T((56,-39))],'Y':[T((48.4,-17))],'B':[T((57.4,-8))],'A':[T((48.4,1))],'X':[T((35,-3.6)),T((35,33))]}
def switch(s,cx,cy):
    d=Dev(cx,cy,0.95); body_pad(s,d,NS_HALF,(26,64),(34,54)); k=d.k; T=d.T
    for p in [(-40,-9),(18,12)]: s.circ(T(p),11*k,WELL); stick(s,T(p),8.5*k)
    s.circ(T((-20,12)),10.5*k,WELL); dpad(s,T((-20,12)),8*k,[True]*4)
    for (x,y,L) in [(40,-18,'X'),(49,-9,'A'),(40,0,'B'),(31,-9,'Y')]:  # printed letters
        c=T((x,y)); s.circ(c,5.0*k,ACCENT_HI); s.circ(c,3.9*k,INK)
        fn,w,h,ns=CAPS[FACE_LET[L]]; q=0.42; s.img('font/'+fn,c[0]-w/4*q,c[1]-h/4*q,w/2*q,h/2*q)
    for x,f in ((-13,minus_sym),(13,plus_sym)):
        c=T((x,-17)); s.circ(c,3.4*k,DIM); s.circ(c,2.6*k,INK); f(s,c,0.5)
    c=T((-8,-5)); s.rr([c[0]-2.2*k,c[1]-2.2*k,4.4*k,4.4*k],0.8*k,DIM); c=T((8,-5)); s.circ(c,2.6*k,DIM); s.circ(c,1.8*k,INK)
    return {'LT':[T((-54,-39))],'LB':[T((-63,-27))],'LS':[T((-51,-9))],'DP':[T((-30.5,12))],'VIEW':T((-13,-20.4)),
            'RT':[T((54,-39))],'X':[T((45,-18))],'A':[T((54,-9))],'B':[T((45,0))],'Y':[T((31,-4)),T((31,28))]}
DECK=[]
for (cx_,cy_),rx,ry,a0,a1 in [((65,415),65,66,180,270),((1135,415),65,66,270,360),((1080,699),120,125,0,90),((120,699),120,125,90,180)]:
    for i in range(7):
        a=math.radians(a0+(a1-a0)*i/6); DECK.append((cx_+rx*math.cos(a),cy_+ry*math.sin(a)))
GRIP=[(4,524),(40,524),(52,545),(52,640),(132,772),(175,799),(262,801),(262,818),(118,818),(62,800),(24,764),(6,705)]
def deck(s,cx,cy,KD=0.12):
    T=lambda q:(cx+(q[0]-600)*KD, cy+(q[1]-586.5)*KD); R=lambda x,y,w,h:[*T((x,y)),w*KD,h*KD]
    for m in (False,True):
        f=(lambda x,w:1200-x-w) if m else (lambda x,w:x)
        s.rr(R(f(60,100),296,100,60),2.4,ACCENT,DEEP); s.rr(R(f(30,135),320,135,52),2.8,ACCENT_HI,ACCENT)
    o=[T(p) for p in DECK]; s.poly(grow(o,1.4),ACCENT_HI,ACCENT); s.poly(o,BODY,BODY_LOW)
    for m in (False,True): s.poly([T((1200-x,y) if m else (x,y)) for x,y in GRIP],BODY_LOW,WELL)
    sc=R(250,374,700,426); s.rr(sc,3,DIM); s.rr([sc[0]+0.7,sc[1]+0.7,sc[2]-1.4,sc[3]-1.4],2.5,WELL,(0.02,0.012,0.008))
    for x0 in (100,975):
        r=R(x0,524,125,125); s.rr(r,2.5,DIM); s.rr([r[0]+0.8,r[1]+0.8,r[2]-1.6,r[3]-1.6],2,INK)
    s.circ(T((75,424)),8.4,WELL); dpad(s,T((75,424)),6.8,[True]*4)
    for x in (187,1013): s.circ(T((x,445)),7.0,WELL); stick(s,T((x,445)),5.8)
    for (x,y) in [(1125,390),(1159,424),(1125,458),(1091,424)]:
        c=T((x,y)); s.circ(c,2.9,ACCENT_HI); s.circ(c,2.2,INK); s.circ(c,1.1,ACCENT,0.6)
    for x,f in ((222,view_sym),(978,menu_sym)):
        c=T((x,372)); s.circ(c,2.5,DIM); s.circ(c,1.9,INK); f(s,c,0.42)
    for x,qam in ((171,False),(1029,True)):
        c=T((x,745)); r=[c[0]-3.8,c[1]-2,7.6,4]; s.rr(r,1.4,DIM); s.rr([r[0]+0.6,r[1]+0.6,r[2]-1.2,r[3]-1.2],1,INK)
        if qam:
            for dx in (-1.5,0,1.5): s.circ((c[0]+dx,c[1]),0.4,DIM)
        else: s.circ(c,0.8,DIM)
    return {'LT':[T((60,312))],'LB':[T((30,340))],'DP':[T((10,424))],'LS':[T((187,391)),T((187,272))],'VIEW':T((222,353)),
            'RT':[T((1140,312))],'Y':[T((1147,390))],'B':[T((1181,424))],'A':[T((1147,458))],'X':[T((1091,446)),T((1091,505))]}

# ---------- leader lines ----------
STEP=19.0; GL=172.0; GR=338.0; LINE_L=174.0; LINE_R=336.0
def seg_cross(a,b,c,d):
    def box(p,q): return (min(p[0],q[0]),max(p[0],q[0]),min(p[1],q[1]),max(p[1],q[1]))
    A=box(a,b); B=box(c,d); e=0.6
    return not (A[1]<B[0]-e or B[1]<A[0]-e or A[3]<B[2]-e or B[3]<A[2]-e)
def crossings(lines):
    bad=[]
    for li,lj in itertools.combinations(lines,2):
        if li['grp']==lj['grp']: continue
        for a,b in zip(li['pts'],li['pts'][1:]):
            for c,d in zip(lj['pts'],lj['pts'][1:]):
                if seg_cross(a,b,c,d): bad.append((li['name'],lj['name']))
    return bad
def place_rows(items,top,bottom):
    ys=[]; prev=top-STEP
    for it in items:
        want=it['ey']-it.get('lead_row',(it['n']-1)/2)*STEP; y=max(want,prev+STEP); ys.append(y); prev=y+(it['n']-1)*STEP
    over=prev-bottom
    for i in range(len(ys)-1,-1,-1):
        if over<=0: break
        ys[i]-=over
        if i>0:
            gap=ys[i]-(ys[i-1]+(items[i-1]['n']-1)*STEP)-STEP; over=-gap if gap<0 else 0
    return ys
def build(side,it,xcol):
    ex,ey=it['path'][-1]; pts=[(xcol,it['ylead'])]
    if abs(it['ylead']-ey)>0.3: pts+=[(it['xb'],it['ylead']),(it['xb'],ey)]
    pts+=list(reversed(it['path'])); clean=[pts[0]]
    for p in pts[1:]:
        if abs(p[0]-clean[-1][0])>0.01 or abs(p[1]-clean[-1][1])>0.01: clean.append(p)
    return {'name':it['name'],'grp':it['name'],'pts':clean,'end':it['path'][0]}
def route(side,items,top,bottom,extra=()):
    items=sorted(items,key=lambda it:it['ey']); ys=place_rows(items,top,bottom)
    xcol=LINE_L if side=='L' else LINE_R
    for it,y in zip(items,ys):
        it['y0']=y
        if it['n']>1: it['ylead']=min(max(it['ey'],y),y+(it['n']-1)*STEP)
        else: it['ylead']=y
    need=[it for it in items if abs(it['ylead']-it['ey'])>0.3]
    ex=[it['path'][-1][0] for it in items]
    lim=(min(ex)-2.0) if side=='L' else (max(ex)+2.0)
    span=abs(lim-xcol)-3.0
    lines=[]
    for perm in itertools.permutations(range(len(need))):
        for idx,it in enumerate(need):
            f=(perm[idx]+1)/(len(need)+1); it['xb']=(xcol+1.5+f*span) if side=='L' else (xcol-1.5-f*span)
        lines=[build(side,it,xcol) for it in items]
        if not crossings(lines+list(extra)): return lines,items
    print('CROSSING',side,crossings(lines+list(extra))); return lines,items
def draw_lines(s,lines):
    t=0.7
    for l in lines:
        for a,b in zip(l['pts'],l['pts'][1:]):
            if abs(a[1]-b[1])<0.01: s.rect([min(a[0],b[0])-t/2,a[1]-t/2,abs(a[0]-b[0])+t,t],ACCENT,0.95)
            else: s.rect([a[0]-t/2,min(a[1],b[1])-t/2,t,abs(a[1]-b[1])+t],ACCENT,0.95)
        if l.get('end'): s.circ(l['end'],1.3,ACCENT_HI)
def panel(s,title):
    x,y,w,h=40,30,400,282
    s.rect([x,y,w,h],INK,0.88); s.rect([x,y+h-1,w,1],ACCENT_HI); s.rect([x,y,w,1],ACCENT_HI); s.rect([x+16,54,w-32,1],ACCENT_HI,0.5)
    w_=tw(title,15); text(s,title,240-w_/2,44,15)
def rows(s,side,items,draw_glyph):
    for it in items:
        for r,(glyph,label) in enumerate(it['rows']):
            y=it['y0']+r*STEP; gw=draw_glyph(s,side,glyph,y)
            if side=='L': w=tw(label); text(s,label,GL-gw-(4 if gw else 0)-w,y)
            else: text(s,label,GR+gw+(4 if gw else 0),y)
        if it['n']>1:  # bracket: a stub from each row joined by a vertical
            xb=LINE_L if side=='L' else LINE_R; first=it.get('bracket_from',0)
            y0=it['y0']+first*STEP; y1=it['y0']+(it['n']-1)*STEP
            s.rect([xb-0.35,y0-0.35,0.7,y1-y0+0.7],ACCENT,0.95)
            for r in range(first,it['n']):
                y=it['y0']+r*STEP; gx=GL if side=='L' else GR; s.rect([min(xb,gx)-0.35,y-0.35,abs(xb-gx)+0.7,0.7],ACCENT,0.95)
def pad_glyph(dev):
    def g(s,side,glyph,y):
        slot=20.0; cx=(GL-slot/2) if side=='L' else (GR+slot/2); c=(cx,y); kind=glyph[0]
        if kind=='pill': pill(s,PILLS[dev][glyph[1]],c)
        elif kind=='face': face_prompt(s,dev,glyph[1],c)
        elif kind=='sys': sys_prompt(s,dev,glyph[1],c)
        elif kind=='stick': stick_prompt(s,'L',c)
        elif kind=='dpad': dpad(s,c,PROMPT/2+0.5,glyph[1])
        return slot
    return g
def controller_picture(s,dev,title='Controller'):
    panel(s,title)
    cx,cy=255.0,(202.0 if dev=="deck" else 196.0)
    tg={'xbox':xbox,'ps5':ps5,'switch':switch,'deck':deck}[dev](s,cx,cy)
    L=[dict(name='LT',path=tg['LT'],n=1,rows=[(('pill','LT'),'Aim (hold)')]),
       dict(name='LB',path=tg['LB'],n=1,rows=[(('pill','LB'),'Ashley: follow / wait')]),
       dict(name='LS',path=tg['LS'],n=1,rows=[(('stick',),'Move / aim')]),
       dict(name='DP',path=tg['DP'],n=3,rows=[(('dpad',[False,True,False,False]),'Turn around'),(('dpad',[False,False,True,True]),'While aiming - Dodge'),(('dpad',[True,False,False,False]),'While aiming - Step forward')])]
    R=[dict(name='RT',path=tg['RT'],n=1,rows=[(('pill','RT'),'While aiming - Fire')]),
       dict(name='Y',path=tg['Y'],n=1,rows=[(('face','Y'),'Inventory / Map')]),
       dict(name='X',path=tg['X'],n=1,rows=[(('face','X'),'Reload')]),
       dict(name='B',path=tg['B'],n=1,rows=[(('face','B'),'Knife')]),
       dict(name='A',path=tg['A'],n=1,rows=[(('face','A'),'Action / Pick up')])]
    for it in L+R: it['ey']=it['path'][-1][1]
    # Controls: top centre (View glyph + label), its line straight down to the button
    v=tg['VIEW']; lab='Controls'; w=tw(lab)+4+PROMPT; x0=240-w/2; ty=112.0; gx=x0+PROMPT/2; ymid=ty+PROMPT/2+4
    pts=[(gx,ty+PROMPT/2),(gx,ymid),(v[0],ymid),(v[0],v[1])] if abs(gx-v[0])>0.3 else [(gx,ty+PROMPT/2),(v[0],v[1])]
    vl={'name':'VIEW','grp':'VIEW','pts':pts,'end':v}
    ll,L=route("L",L,100,304,[vl]); rl,R=route("R",R,100,304,[vl])
    bad=crossings(ll+rl+[vl])
    draw_lines(s,ll+rl+[vl])
    sys_prompt(s,dev,'view',(gx,ty)); text(s,lab,x0+PROMPT+4,ty)
    rows(s,'L',L,pad_glyph(dev)); rows(s,'R',R,pad_glyph(dev))
    return bad

# ---------- keyboard + mouse ----------
KEYS=[('Esc',0,0,20),('F1',96,0,16),('Tab',0,19,22),('Q',24,19,16),('W',42,19,16),('E',60,19,16),('R',78,19,16),
      ('A',28,38,16),('S',46,38,16),('D',64,38,16),('F',82,38,16),('Shift',0,57,34),('Space',100,57,34)]
def keyboard_picture(s):
    panel(s,'Keyboard and mouse')
    k=0.85; ox,oy=164.4,132.0; T=lambda p:(ox+p[0]*k,oy+p[1]*k); P=lambda pts:[T(p) for p in pts]
    kc={}
    for name,x,y,w in KEYS:
        X,Y=T((x,y)); keycap(s,name,[X,Y,w*k,16*k],(12.0 if len(name)==1 else 10.0)*k); kc[name]=(x,y,w)
    MX,MY,MW,MH=150,6,28,46; X,Y=T((MX,MY)); mouse(s,[X,Y,MW*k,MH*k],None)
    L=[dict(name='Q',path=P([(32,19),(32,-6)]),n=1,rows=[(['Q'],'Ashley: follow / wait')]),
       dict(name='TAB',path=P([(-0.5,27.5)]),n=1,rows=[(['Tab'],'Inventory / Map')]),
       dict(name='SHIFT',path=P([(-0.5,65)]),n=4,lead_row=2,bracket_from=1,rows=[(None,'With Shift:'),(['S'],'Turn around'),(['AD'],'While aiming - Dodge'),(['W'],'While aiming - Step forward')]),
       dict(name='WASD',path=P([(36,54.5),(36,80)]),n=1,rows=[(['WASD'],'Move / aim')]),
       dict(name='F',path=P([(90,54.5),(90,92)]),n=1,rows=[(['F'],'Knife')])]
    R=[dict(name='E',path=P([(68,18.5),(68,-26)]),n=1,rows=[(['E'],'Action / Pick up')]),
       dict(name='R',path=P([(86,18.5),(86,-18)]),n=1,rows=[(['R'],'Reload')]),
       dict(name='F1',path=P([(104,-0.5),(104,-10)]),n=1,rows=[(['F1'],'Controls')]),
       dict(name='LMB',path=P([(157,MY),(157,-2)]),n=1,rows=[(('mouse','L'),'While aiming - Fire')]),
       dict(name='RMB',path=P([(MX+MW,14)]),n=1,rows=[(('mouse','R'),'Aim (hold)')]),
       dict(name='MOVE',path=P([(MX+MW/2,MY+MH),(MX+MW/2,62)]),n=1,rows=[(('mouse','M'),'While aiming - Aim')]),
       dict(name='SPACE',path=P([(117,73.5),(117,86)]),n=1,rows=[(['Space'],'Fire')])]
    for it in L+R: it['ey']=it['path'][-1][1]
    # extra branches: Esc joins Tab's line; S and D join the WASD bus
    ex=[]; esc=T((-0.5,8)); tab=T((-0.5,27.5)); xj=esc[0]-2.5
    ex.append({'name':'TABx','grp':'TAB','pts':[esc,(xj,esc[1]),(xj,tab[1])],'end':esc})
    bus_y=T((0,80))[1]
    for n in ('S','D'):
        p=T((kc[n][0]+8,54.5)); ex.append({'name':'WASDx','grp':'WASD','pts':[p,(p[0],bus_y),(T((36,0))[0],bus_y)],'end':p})
    ll,L=route('L',L,64,306,ex); rl,R=route('R',R,64,306,ex)
    bad=crossings(ll+rl+ex)
    draw_lines(s,ll+rl+ex)
    def g(s,side,glyph,y):
        if glyph is None: return 0
        if isinstance(glyph,tuple):
            slot=20.0; cx=(GL-slot/2) if side=='L' else (GR+slot/2); mouse_prompt(s,(cx,y),glyph[1]); return slot
        w=sum(key_w(x) for x in glyph); x0=(GL-w) if side=='L' else GR
        for kk in glyph: kw=key_w(kk); keycap(s,kk,[x0,y-7,kw,14]); x0+=kw
        return w
    rows(s,'L',L,g); rows(s,'R',R,g)
    return bad
def keyboard_asis(s):
    panel(s,'Keyboard and mouse'); ox,oy=172,66; kk=17
    keys=[("Esc",0,0,22,1),("F1",28,0,kk,1),("Tab",0,22,24,1),("Q",26,22,kk,1),("W",45,22,kk,1),("E",64,22,kk,1),("R",83,22,kk,1),("A",31,41,kk,1),("S",50,41,kk,1),("D",69,41,kk,1),("F",88,41,kk,1),("Shift",0,60,36,1),("Z",38,60,kk,0),("X",57,60,kk,0),("C",76,60,kk,0),("Space",95,60,25,1)]
    for n,x,y,w,lit in keys:
        r=[ox+x,oy+y,w,kk]
        if lit: keycap(s,n,r)
        else: s.rr(r,2.5,DIM); s.rr([r[0]+1,r[1]+1,r[2]-2,r[3]-2.5],1.8,INK)
    mouse(s,[ox+122,oy+4,32,56],None)
    rws=[(0,['WASD'],"Move / aim"),(0,['Shift','S'],"Turn around (aiming: dodge back)"),(0,['Shift','AD'],"While aiming - Dodge"),(0,['Shift','W'],"While aiming - Step forward"),
         (0,['E'],"Action / Pick up"),(0,['R'],"Reload"),(0,['F'],"Knife"),(0,['Q'],"Ashley: follow / wait"),
         (1,('M','R'),"Aim (hold)"),(1,('M','M'),"While aiming - Aim"),(1,('M','L'),"While aiming - Fire"),(1,['Space'],"Fire"),(1,['Tab'],"Inventory / Map (Esc too)"),(1,['F1'],"Controls")]
    n=[0,0]; COLS=[56,262]
    for col,p,lab in rws:
        x=COLS[col]; cy=166+19*n[col]; n[col]+=1
        if isinstance(p,tuple):
            if p[1]=='M': mouse_prompt(s,(x+11,cy),'M'); end=x+23
            else: mouse(s,[x+2,cy-8.5,12,17],p[1]); end=x+14
        else:
            kx=x
            for i,kn in enumerate(p):
                if i: text(s,'+',kx+1,cy,10,True); kx+=8
                w=max(tw(kn,10)+6,PROMPT); keycap(s,kn,[kx,cy-7,w,14],10.0); kx+=w
            end=kx
        text(s,lab,max(x+52,end+6),cy)

# ---------- scheme icons (notice.rs style) ----------
PAD_BODY=[(165,285),(230,262),(290,246),(318,252),(342,268),(372,300),(398,326),(430,338),(550,338),(582,326),(608,300),(638,268),(662,252),(690,246),(750,262),(815,285),(848,318),(878,410),(902,510),(915,610),(912,705),(888,778),(842,802),(800,785),(745,722),(695,665),(660,650),(320,650),(285,665),(235,722),(180,785),(138,802),(92,778),(68,705),(65,610),(78,510),(102,410),(132,318),(148,300),(157,291)]
PAD_BAND=[(182,250),(205,220),(255,200),(305,186),(338,188),(378,210),(602,210),(642,188),(675,186),(725,200),(775,220),(798,250),(745,236),(690,228),(650,238),(590,304),(550,316),(430,316),(390,304),(330,238)]
def lerp(a,b,t): return tuple(a[i]+(b[i]-a[i])*t for i in range(3))
def icon_xbox(s,c):
    k,ox,oy=32/850,490,495; pt=lambda q:(c[0]+(q[0]-ox)*k,c[1]+(q[1]-oy)*k); sh=lambda y: lerp(ACCENT_HI,DEEPI,min(max((y-185)/617,0),1))
    s.poly([pt(q) for q in PAD_BAND],sh(186),sh(316)); s.poly([pt(q) for q in PAD_BODY],sh(246),sh(802)); s.circ(pt((490,262)),30*k,HOLE)
    for x,y in [(255,395),(378,532)]:
        cx,cy=pt((x,y)); s.rr([cx-66*k,cy-22*k,132*k,44*k],10*k,HOLE); s.rr([cx-22*k,cy-66*k,44*k,132*k],10*k,HOLE)
    for x in [423,555]: s.circ(pt((x,395)),18*k,HOLE)
    for x,y in [(723,335),(665,395),(783,395),(723,455)]: s.circ(pt((x,y)),26*k,HOLE)
    s.circ(pt((602,528)),62*k,HOLE); s.circ(pt((602,528)),47*k,sh(528))
def icon_kbd(s,c):
    k,ox,oy=32/1484,960,959; pt=lambda q:(c[0]+(q[0]-ox)*k,c[1]+(q[1]-oy)*k)
    x0,y0=pt((218,585)); s.rr([x0,y0,1484*k,748*k],100*k,ACCENT_HI,DEEPI)
    def key(x,y,w): kx,ky=pt((x,y)); s.rr([kx,ky,w*k,97*k],16*k,HOLE)
    for row in range(3):
        for col in range(9): key(322+col*147.5,690+row*148,97)
    for col in [0,1,7,8]: key(322+col*147.5,1133,97)
    key(617,1133,686)
def icon_deck(s,c):
    k=40/1200; pt=lambda q:(c[0]+(q[0]-600)*k,c[1]+(q[1]-586.5)*k)
    s.poly([pt(q) for q in DECK],ACCENT_HI,DEEPI)
    def hr(x,y,w,h,r): X,Y=pt((x,y)); s.rr([X,Y,w*k,h*k],r*k,HOLE)
    hr(250,374,700,426,28); hr(25,408,100,32,8); hr(59,374,32,100,8)
    for x in (187,1012): s.circ(pt((x,436)),38*k,HOLE)
    for x,y in [(1125,390),(1159,424),(1125,458),(1091,424)]: s.circ(pt((x,y)),18*k,HOLE)
    hr(100,524,125,125,22); hr(975,524,125,125,22)
# PS5 / Switch icons: same idea, units of the controls drawings (0,0 centre), k ~ 0.2
IK=0.205
def icon_body(s,c,half,shoulder_x,shoulder_y):
    pt=lambda q:(c[0]+q[0]*IK,c[1]+q[1]*IK); o=[pt(q) for q in smooth(mirror_half(half),5)]
    for side in (-1,1):
        X,Y=pt((side*shoulder_x,shoulder_y)); s.rr([X-15*IK,Y,30*IK,7*IK],2.5*IK,ACCENT_HI)
    s.poly(o,ACCENT_HI,DEEPI); return pt
def cross_hole(s,pt,p,a=9.0,t=3.2):
    cx,cy=pt(p); s.rr([cx-a*IK,cy-t*IK,2*a*IK,2*t*IK],1.2*IK,HOLE); s.rr([cx-t*IK,cy-a*IK,2*t*IK,2*a*IK],1.2*IK,HOLE)
def icon_ps5(s,c):
    c=(c[0],c[1]+0.8); pt=icon_body(s,c,PS_HALF,47,-37)
    X,Y=pt((-20,-27)); s.rr([X,Y,40*IK,22*IK],3*IK,HOLE)              # touchpad
    cross_hole(s,pt,(-46,-8))                                          # D-pad
    for x,y in [(46,-16),(54,-8),(46,0),(38,-8)]: s.circ(pt((x,y)),3.4*IK,HOLE)
    for x in (-20,20): s.circ(pt((x,16)),8.5*IK,HOLE)                  # sticks, symmetric and low
def icon_switch(s,c):
    c=(c[0],c[1]+0.5); pt=icon_body(s,c,NS_HALF,44,-35)
    s.circ(pt((-40,-9)),8.5*IK,HOLE); s.circ(pt((18,12)),8.5*IK,HOLE)  # left stick high, right stick low
    cross_hole(s,pt,(-20,12))
    for x,y in [(40,-17),(48,-9),(40,-1),(32,-9)]: s.circ(pt((x,y)),3.4*IK,HOLE)
    cx,cy=pt((-13,-18)); s.rect([cx-3*IK,cy-1*IK,6*IK,2*IK],HOLE)        # minus
    cx,cy=pt((13,-18)); s.rect([cx-3*IK,cy-1*IK,6*IK,2*IK],HOLE); s.rect([cx-1*IK,cy-3*IK,2*IK,6*IK],HOLE)  # plus
ICONS={'kbd':icon_kbd,'xbox':icon_xbox,'deck':icon_deck,'ps5':icon_ps5,'switch':icon_switch}
def notice_icon(s,kind):
    ix,iw,ih=432,44,30; s.rect([ix,4,iw,ih],INK,0.5); s.rect([ix,33,iw,1],ACCENT_HI); ICONS[kind](s,(ix+iw/2,4+ih/2-0.5))
