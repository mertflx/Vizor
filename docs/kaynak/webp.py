"""python webp.py <ad> [en|tr] [kalite=0.7] -> <ad>[-tr].webp
cek.py'nin ffmpeg çıktısı koyu zeminde iz bırakıyor; burada her karede yalnız değişen
dikdörtgen üzerine yazılır (karıştırmasız), duran kareler yüksek kalitede."""
import sys,base64,pathlib,struct
from playwright.sync_api import sync_playwright
d=pathlib.Path(__file__).resolve().parent
ad=sys.argv[1]; dil=sys.argv[2] if len(sys.argv)>2 else 'en'; kal=float(sys.argv[3]) if len(sys.argv)>3 else .7
W,H=1600,860
JS='''async([u,q,tam])=>{const im=new Image();im.src=u;await im.decode();
const c=window.c||(window.c=new OffscreenCanvas(1600,860)),x=window.x||(window.x=c.getContext('2d',{willReadFrequently:true}));
x.clearRect(0,0,1600,860);x.drawImage(im,0,0);const n=x.getImageData(0,0,1600,860),a=new Uint32Array(n.data.buffer),o=window.o;
let x0=1600,y0=860,x1=-1,y1=-1;
if(o)for(let j=0,i=0;j<860;j++)for(let k=0;k<1600;k++,i++)if(a[i]!==o[i]){if(k<x0)x0=k;if(k>x1)x1=k;if(j<y0)y0=j;y1=j}
window.o=a;if(o&&x1<0&&!tam)return null;if(!o||tam){x0=0;y0=0;x1=1599;y1=859}
x0&=~1;y0&=~1;const w=x1-x0+1,h=y1-y0+1,k=new OffscreenCanvas(w,h);k.getContext('2d').putImageData(n,-x0,-y0);
const b=new Uint8Array(await(await k.convertToBlob({type:'image/webp',quality:q})).arrayBuffer());
let s='';for(let i=0;i<b.length;i+=32768)s+=String.fromCharCode(...b.subarray(i,i+32768));return[x0,y0,w,h,btoa(s)]}'''
u24=lambda v:struct.pack('<I',v)[:3]
chunk=lambda t,p:t+struct.pack('<I',len(p))+p+(b'\0' if len(p)%2 else b'')
def veri(b): # tek kare webp -> ALPH/VP8 parçaları
    i,out=12,b''
    while i<len(b):
        t=b[i:i+4];n=struct.unpack('<I',b[i+4:i+8])[0]
        if t in(b'ALPH',b'VP8 ',b'VP8L'): out+=b[i:i+8+n+n%2]
        i+=8+n+n%2
    return out
with sync_playwright() as pw:
    br=pw.chromium.launch(executable_path=r"C:\Program Files\Google\Chrome\Application\chrome.exe",args=['--allow-file-access-from-files'])
    pg=br.new_page(viewport={'width':W,'height':H}); pg.on('pageerror',lambda e:print('HATA',e))
    pg.goto((d/(ad+'.html')).as_uri()+'?dil='+dil); pg.evaluate("document.fonts.ready.then(()=>1)")
    n=round(pg.evaluate('window.SURE')*25); png=[]
    for i in range(n):
        pg.evaluate('t=>{kare(t)}',i/n); png.append(pg.screenshot(omit_background=True))
    enc=br.new_page(); kareler=[]; durgun=0
    for i,p in enumerate(png):
        durgun=durgun+1 if i and p==png[i-1] else 0
        tam=i==0 or durgun==2 # duran an: tüm kareyi temiz yeniden yaz
        r=enc.evaluate(JS,['data:image/png;base64,'+base64.b64encode(p).decode(),.9 if tam else kal,tam])
        if r is None: kareler[-1][4]+=40
        else: kareler.append([r[0],r[1],r[2],r[3],40,veri(base64.b64decode(r[4]))])
    br.close()
body=chunk(b'VP8X',bytes([0x12,0,0,0])+u24(W-1)+u24(H-1))+chunk(b'ANIM',bytes(6))
for x,y,w,h,ms,v in kareler:
    body+=chunk(b'ANMF',u24(x//2)+u24(y//2)+u24(w-1)+u24(h-1)+u24(ms)+b'\x02'+v)
f=d/(ad+('-tr' if dil=='tr' else '')+'.webp')
f.write_bytes(b'RIFF'+struct.pack('<I',len(body)+4)+b'WEBP'+body)
print(f.name,n,'kare',len(kareler),'parça',round(f.stat().st_size/1e6,2),'MB')
