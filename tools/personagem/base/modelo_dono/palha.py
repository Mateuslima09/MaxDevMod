# The straw hat of the owner's picture (exec'd by cabeca.py): crown with the pinched top, wide brim lined in blue with palms,
# round patch, black cord round the crown and a chin cord with a wooden bead. Measures read off his picture: 1 px = .00167 m.
def palha():
    yc=-.012; z0=1.832; H=.142; N=48; rx,ry=.252,.242; T=2048
    # --- picture: [0:1024,0:1024] brim top, [0:1024,1024:] lining, [1024:1700,0:2048] crown wall, crown top in the middle of the brim top
    rg=np.random.RandomState(3)
    def trama(s,h,w=.0078):   # flat straws about 8 mm wide crossing on the slant, each over two and under two, as in his photos
        p=(s+h)/(w*1.414); q=(s-h)/(w*1.414); i_=np.floor(p); j_=np.floor(q); u=p-i_; v=q-j_; cima=((i_+j_)%4)<2
        fx=np.where(cima,v,u); fio=np.where(cima,j_,i_); ao=np.where(cima,(p-((i_+j_)%4)),(q-((i_+j_)%4-2))); comp=np.where(cima,(((i_+j_)%4)+u)/2,(((i_+j_)%4-2)+v)/2)
        a=(np.sin(fio*127.1+np.where(cima,17.3,91.7)+np.floor(np.where(cima,i_-(i_+j_)%4,j_-((i_+j_)%4-2)))*41.3)*43758.5453)%1
        veia=.5+.5*np.sin(fx*31+a*40)*np.sin(fx*13+a*9); luz=.93+.07*veia; borda=np.minimum(fx,1-fx); luz*=.55+.45*np.clip(borda/.10,0,1)**.7; ponta=np.minimum(comp,1-comp); luz*=.70+.30*np.clip(ponta/.13,0,1)**.8; luz*=.90+.13*a
        c=np.array([.955,.905,.70])*(1-a[...,None]*.5)+np.array([.90,.81,.55])*a[...,None]*.5; return np.clip(c*luz[...,None],0,1)
    im=np.zeros((T,T,4),np.float32); im[...,3]=1; g=(np.arange(1024)+.5)/1024*2-1; X,Y=np.meshgrid(g,g); r=np.hypot(X,Y); a=np.arctan2(Y,X)
    im[:1024,:1024,:3]=trama(a*np.maximum(r,.2)*rx*1.0,r*rx)*(.88+.12*np.clip((r-.45)/.2,0,1))[...,None]
    def foto(n): q=bpy.data.images.load(S+'/palha/'+n,check_existing=True); w,h=q.size; p=np.empty(w*h*4,np.float32); q.pixels.foreach_get(p); return p.reshape(h,w,4)
    im[:1024,1024:,:3]=foto('palha_forro.png')[...,:3]*(.80+.20*np.clip((r-.42)/.25,0,1))[...,None]
    sx,hz=np.meshgrid((np.arange(2048)+.5)/2048*.76,(np.arange(600)+.5)/600*.20); im[1024:1624,:,:3]=trama(sx*.99,hz)*(.80+.20*np.clip(hz/.03,0,1))[...,None]
    im[1640:1640+400,:400,:3]=foto('palha_escudo.png')[(np.arange(400)*1.28).astype(int)][:,(np.arange(400)*1.28).astype(int),:3]
    im[1640:1800,440:600,:3]=(.055,.06,.075); im[1640:1800,640:800,:3]=np.array([.80,.62,.38])*(.92+.08*np.sin(np.arange(160)/160*np.pi*9))[:,None,None]; im[1640:1800,840:1000,:3]=(.50,.40,.25)
    img=bpy.data.images.new('chapeu_palha',T,T); img.pixels.foreach_set(im.ravel()); img.update(); img.pack()
    co=[]; fc=[]; uv=[]; pes=[]
    def ponto(p,w=1.): co.append(tuple(p)); pes.append(w); return len(co)-1
    def quad(ids,uvs): fc.append(tuple(ids)); uv.append([tuple(q) for q in uvs])
    LISO=lambda x,y:((x+.5)/T,(y+.5)/T)
    def tubo(cam,raio,cor,pesos=None,fecha=False,n=6):
        cam=np.array(cam,float); m=len(cam); tg=(np.roll(cam,-1,0)-np.roll(cam,1,0)) if fecha else np.gradient(cam,axis=0); tg/=np.linalg.norm(tg,axis=1,keepdims=True).clip(1e-9); an=[]; ref=np.array([0,0,1.]) if fecha else np.array([0,1.,0])
        for i in range(m):
            e=np.cross(tg[i],ref); e/=np.linalg.norm(e).clip(1e-9); f=np.cross(tg[i],e); an.append([ponto(cam[i]+raio*(math.cos(2*math.pi*k/n)*e+math.sin(2*math.pi*k/n)*f),1 if pesos is None else pesos[i]) for k in range(n)])
        for i in range(m if fecha else m-1):
            for k in range(n): j=(i+1)%m; q=(an[i][k],an[i][(k+1)%n],an[j][(k+1)%n],an[j][k]); quad(q,[LISO(cor[0]+x,cor[1]+y) for x,y in ((0,0),(20,0),(20,20),(0,20))])
        return an
    A=np.linspace(0,2*np.pi,N,endpoint=False)
    def parede(t,a):   # crown: straight sides seen from the side, tapered and pinched seen from the front
        wx=I(t,[0,.2,.40,.50,.62,.78,.92,1],[.112,.109,.105,.099,.086,.075,.063,.048]); wy=I(t,[0,.4,.75,.9,1],[.134,.128,.120,.110,.090]); c,s=math.cos(a),math.sin(a); e=.90
        x=wx*math.copysign(abs(c)**e,c); y=wy*math.copysign(abs(s)**e,s); f=math.exp(-((t-.80)/.17)**2)*(math.exp(-((y+.070)/.034)**2)); x-=math.copysign(.013,x)*f*min(1,abs(x)/.03); return np.array([x,yc+y,z0+H*(1-(1-t)**1.25)])
    ts=[0,.12,.25,.38,.5,.62,.73,.83,.92,1]; an=[[ponto(parede(t,a)) for a in A] for t in ts]; hs=np.array([t*H for t in ts])
    for i in range(len(ts)-1):
        for k in range(N): j=(k+1)%N; ua,ub=k/N,(k+1)/N; quad((an[i][k],an[i][j],an[i+1][j],an[i+1][k]),[(ua,.5+hs[i]/.20*600/T),(ub,.5+hs[i]/.20*600/T),(ub,.5+hs[i+1]/.20*600/T),(ua,.5+hs[i+1]/.20*600/T)])
    topo=an[-1]; ultimo=topo; rz_=[.86,.68,.48,.28]
    pt=lambda p:(.25+(p[0])/rx*.25,.25+(p[1]-yc)/ry*.25)
    def alto(x,y): v=(y-yc)/.09; return z0+H+.010*(1-min(1,(x/.052)**2*.6+v*v))-.020*math.exp(-(x/.019)**2)*max(0,1-1.0*v*v)
    for i in topo:   # the rim of the top follows the crease too
        x,y,z=co[i]; co[i]=(x,y,z0+H-.003*math.exp(-(x/.016)**2))
    for q in rz_:
        nv=[]
        for i in topo: x,y,z=co[i]; x*=q; y=yc+(y-yc)*q; nv.append(ponto((x,y,alto(x,y))))
        for k in range(N): j=(k+1)%N; z=(ultimo[k],ultimo[j],nv[j],nv[k]); quad(z,[pt(co[v]) for v in z])
        ultimo=nv
    c_=ponto((0,yc,alto(0,yc)))
    for k in range(N): z=(ultimo[k],ultimo[(k+1)%N],c_); quad(z,[pt(co[v]) for v in z])
    def aba(q,a): b=parede(0,a); c,s=math.cos(a),math.sin(a); x=b[0]*(1-q)+rx*c*q; y=b[1]*(1-q)+(yc+ry*s)*q; return np.array([x,y,z0-q**1.25*(.018+.042*c*c+.010*max(0,s))+.006*math.sin(math.pi*q)])
    qs=[0,.2,.4,.6,.8,1]; ci=[[ponto(aba(q,a)) for a in A] for q in qs]; ba=[[ponto(aba(q,a)-np.array([0,0,.0035])) for a in A] for q in [-.16]+qs]
    du=lambda p,o_:(o_+.25+p[0]/rx*.247,.25+(p[1]-yc)/ry*.247)
    for L_,o_,inv in ((ci,0,False),(ba,.5,True)):
        for i in range(len(L_)-1):
            for k in range(N):
                j=(k+1)%N; z=(L_[i][k],L_[i+1][k],L_[i+1][j],L_[i][j]); z=z[::-1] if inv else z; quad(z,[du(co[v],o_) for v in z])
    tubo([aba(1.0,a)-np.array([0,0,.0018]) for a in A],.0046,(450,1650),fecha=True)
    tubo([parede(.05,a)*np.array([1,1,1])+np.array([math.cos(a)*.0030,math.sin(a)*.0030,.004]) for a in A],.0030,(450,1650),fecha=True,n=5)
    # sweat band inside, seen from below
    fa=[[ponto(parede(0,a)*np.array([.985,1,1])-np.array([0,(parede(0,a)[1]-yc)*.015,.0])) for a in A],[ponto(np.array([parede(.3,a)[0]*.95,yc+(parede(.3,a)[1]-yc)*.95,z0+.04])) for a in A]]
    for k in range(N): j=(k+1)%N; quad((fa[0][j],fa[0][k],fa[1][k],fa[1][j]),[LISO(850+x,1650+y) for x,y in ((0,0),(40,0),(40,40),(0,40))])
    # patch on the front, bent with the crown
    def frente(x,t):
        lo,hi=-math.pi,0.
        a=min(np.linspace(-math.pi*.98,-math.pi*.02,240),key=lambda a:abs(parede(t,a)[0]-x)); return parede(t,a)
    R_=.047; tc=.56; centro=frente(0,tc); no=np.array([0,-1,.16]); no/=np.linalg.norm(no); G=[]
    for q in (0,.5,1): G.append([ponto(centro+no*.0045)] if q==0 else [ponto((lambda p:np.array([p[0],p[1]-.0045,p[2]]))(frente(R_*q*math.sin(b),max(.02,tc+R_*q*math.cos(b)/H*.93)))) for b in np.linspace(0,2*np.pi,28,endpoint=False)])
    ue=lambda q,b:((200+196*q*math.sin(b))/T,(1840+196*q*math.cos(b))/T); bs=np.linspace(0,2*np.pi,28,endpoint=False)
    for k in range(28):
        j=(k+1)%28; b,b2=bs[k],bs[k]+2*np.pi/28; quad((G[0][0],G[1][j],G[1][k]),[ue(0,0),ue(.5,b2),ue(.5,b)]); quad((G[1][k],G[1][j],G[2][j],G[2][k]),[ue(.5,b),ue(.5,b2),ue(1,b2),ue(1,b)])
    tubo([np.array(co[i])+np.array([0,.0010,0]) for i in G[2]],.0030,(450,1650),fecha=True,n=5)
    # chin cord: beside the cheeks, under the beard, over the shirt; kept off everything it passes
    alvos=[BVHTree.FromPolygons([tuple(v) for v in V_.tolist()],[tuple(t) for t in T_.tolist()]) for V_,T_ in (malha(bpy.data.objects[n]) for n in ('corpo','barba_cheia','camisa'))]
    def fora(p,fg):
        p=np.array(p,float)
        for _ in range(6):
            for b_ in alvos:
                q,n_,_,d=b_.find_nearest(Vector(p))
                if q is None: continue
                n_=np.array(n_); s=(p-np.array(q))@n_
                if s<fg and d<.05: p=p+n_*(fg-s)
        return p
    conta=fora((0,-.124,1.540),.0145); conta[0]=0; hd_w=lambda z:float(np.clip((z-1.47)/.20,0,1))
    for s in (1,-1):
        # the curve of his picture: nearly a V, a little round at the sides, closing on the bead
        p0,p1,p2,p3=np.array([s*.118,-.052,z0-.016]),np.array([s*.098,-.076,1.705]),np.array([s*.044,conta[1]-.006,1.612]),np.array([s*.004,conta[1]-.002,conta[2]+.012]); t_=np.linspace(0,1,29)[:,None]; cam=(1-t_)**3*p0+3*t_*(1-t_)**2*p1+3*t_*t_*(1-t_)*p2+t_**3*p3
        for _ in range(10):   # pushed off the face and the shirt softly, so the line never gets a corner
            d_=np.array([fora(p,.0045)-p for p in cam]); d_*=(np.linalg.norm(d_,axis=1)<.03)[:,None]; d_[[0,-1]]=0
            for _ in range(5): d_[1:-1]=d_[1:-1]*.4+.3*(d_[2:]+d_[:-2])
            cam+=d_
        print('X cordao',s,'falta cm',round(max(np.linalg.norm(fora(p,.0025)-p) for p in cam)*100,2),'largura',np.abs(cam[::7,0]).round(3))
        tubo(cam,.0024,(450,1650),[hd_w(p[2]) for p in cam],n=5)
        tubo([conta+np.array([s*.002,-.001,-.012]),fora(conta+np.array([s*.003,-.001,-.026]),.005),fora(conta+np.array([s*.011,-.002,-.046]),.005)],.0026,(450,1650),[hd_w(conta[2])]*3,n=5)
    va=[[ponto(conta+.0135*np.array([math.cos(b)*math.sin(f),math.sin(b)*math.sin(f),.9*math.cos(f)]),hd_w(conta[2])) for b in np.linspace(0,2*np.pi,12,endpoint=False)] for f in np.linspace(.18,math.pi-.18,7)]
    for i in range(6):
        for k in range(12): j=(k+1)%12; quad((va[i][k],va[i+1][k],va[i+1][j],va[i][j]),[LISO(650+140*k/12,1650+140*i/6),LISO(650+140*k/12,1650+140*(i+1)/6),LISO(650+140*(k+1)/12,1650+140*(i+1)/6),LISO(650+140*(k+1)/12,1650+140*i/6)])
    me=bpy.data.meshes.new('chapeu_palha'); me.from_pydata([tuple(map(float,c)) for c in co],[],[tuple(map(int,f)) for f in fc]); u=me.uv_layers.new(name='UVMap').data
    for p,q in zip(me.polygons,uv):
        p.use_smooth=True
        for l,x in zip(p.loop_indices,q): u[l].uv=x
    me.use_auto_smooth=True; me.auto_smooth_angle=math.radians(60); o=bpy.data.objects.new('chapeu_palha',me); sc.collection.objects.link(o); mt=bpy.data.materials.new('chapeu_palha'); mt.use_nodes=True; b=mt.node_tree.nodes['Principled BSDF']; b.inputs['Roughness'].default_value=.85; b.inputs['Specular'].default_value=.2; t=mt.node_tree.nodes.new('ShaderNodeTexImage'); t.image=img; mt.node_tree.links.new(t.outputs[0],b.inputs[0]); mt.use_backface_culling=True; me.materials.append(mt)
    pc=[g.name for g in body.vertex_groups if g.name.split(':')[-1]=='Spine2'][0]; vh,vp=o.vertex_groups.new(name=hd),o.vertex_groups.new(name=pc)
    for i,w in enumerate(pes):
        if w>0: vh.add([i],w,'REPLACE')
        if w<1: vp.add([i],1-w,'REPLACE')
    m=o.modifiers.new('esqueleto','ARMATURE'); m.object=arm; print('X palha tri',sum(len(f)-2 for f in fc),'conta',conta.round(3)); return o
import faulthandler; faulthandler.enable(); palha()
