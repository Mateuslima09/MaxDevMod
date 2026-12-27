# poses the character straight from the game's .pma files: do_arquivo.py -- <prefix> <mats> 0 file@frame:angle:elev:size...
import sys,struct,re,numpy as np,bpy; S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad/base/"; from mathutils import Matrix
N=[(n,p) for n,p in re.findall(r'Name:\s+"([^"]+)"\s+Parent:\s+"([^"]*)"',open(S+'jogo3/e_wb_player/base/model/westplay/base/wb_player.pis').read())]
RN={n:np.array([struct.unpack('>f',bytes.fromhex(x))[0] for x in re.findall(r'&([0-9a-f]{8})',m)]).reshape(4,4).T for n,m in re.findall(r'Name:\s+"([^"]+)"\s+Parent:\s+"[^"]*"\s+Matrix: \(([^)]*)\)',open(S+'jogo3/e_wb_player/base/model/westplay/base/wb_player.pis').read())}
def nj(n):
    n=n.split(':')[-1]
    for x,y in (('HandThumb','thumb'),('HandIndex','index'),('HandMiddle','middle'),('HandRing','ring'),('HandPinky','pinky'),('Left','l_'),('Right','r_'),('Fore','fore'),('UpLeg','upleg'),('ToeBase','toe'),('Toe_End','toe_e'),('HeadTop_End','head_e')): n=n.replace(x,y)
    return re.sub(r'[^a-z0-9_]','',n.lower())[:12]
G=np.diag([-1.,1,-1,1])
def pose(f,q):
    arm=bpy.data.objects['esqueleto']; arm.animation_data_clear(); b=open(S+'anim_novas/%s.pma'%f,'rb').read(); n,k=struct.unpack_from('<II',b,4); o=struct.unpack_from('<iiiii',b,64); F=np.frombuffer(b,'<f4',k*14,o[2]+q*k*56).reshape(k,14).astype(float); W={}
    for i,j in enumerate(b[o[1]:o[1]+k]):
        w,x,y,z=F[i,4:8]; L=np.eye(4); L[:3,:3]=np.array([[1-2*(y*y+z*z),2*(x*y-w*z),2*(x*z+w*y)],[2*(x*y+w*z),1-2*(x*x+z*z),2*(y*z-w*x)],[2*(x*z-w*y),2*(y*z+w*x),1-2*(x*x+y*y)]])*F[i,11:14]; L[:3,3]=F[i,8:11]; m,p=N[j]; W[m]=W[p]@L if p else L
    P={b_.name:Matrix((G@W[nj(b_.name)]@np.linalg.inv(RN[nj(b_.name)])@G@np.array(b_.matrix_local)).tolist()) for b_ in arm.data.bones}
    for b_ in arm.data.bones:
        l=b_.matrix_local; arm.pose.bones[b_.name].matrix_basis=l.inverted()@P[b_.name] if not b_.parent else (b_.parent.matrix_local.inverted()@l).inverted()@(P[b_.parent.name].inverted()@P[b_.name])
    bpy.context.view_layer.update()
