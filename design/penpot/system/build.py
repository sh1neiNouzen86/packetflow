from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from renderkit import Canvas,DARK,LIGHT,write_sheet
OUT=Path(__file__).resolve().parent
(OUT/'components').mkdir(exist_ok=True)
frames=[]
for theme,palette in [('dark',DARK),('light',LIGHT)]:
 c=Canvas(1000,820,'Colors '+theme,theme);c.rect(0,0,1000,820,c.c['bg'],12);c.text(40,62,'Colors / '+theme.title(),32,weight=700);c.text(40,94,'Semantic roles. Color is always paired with a label or icon.',16,c.c['muted'])
 for i,(name,color) in enumerate(palette.items()):
  y=130+i*55;c.rect(40,y,72,40,color,6,c.c['border']);c.text(136,y+18,f'packetflow/{theme}/{name}',16,weight=600);c.text(136,y+38,color.upper(),13,c.c['muted'],mono=True)
 c.text(600,158,'STATUS EXAMPLES',13,c.c['muted'],600)
 for y,label,kind in [(190,'Capturing','good'),(236,'Capture gap recorded','warn'),(282,'Permission needed','bad'),(328,'Attribution inferred','blue')]:c.pill(600,y,label,kind,300)
 c.panel(600,404,340,180,'Accessible use');c.text(620,460,'Text uses text/muted roles.',16);c.text(620,494,'Primary actions stay high contrast.',16);c.text(620,528,'Do not encode meaning by hue alone.',16)
 frames.append(('A Colors Dark' if theme=='dark' else 'B Colors Light',c));c.save(OUT/f'colors-{theme}.svg')
c=Canvas(1000,820,'Typography');c.rect(0,0,1000,820,c.c['bg'],12);c.text(40,62,'Typography',32,weight=700);c.text(40,96,'Clear hierarchy / native system typography at implementation',16,c.c['muted'])
for y,name,size,weight,sample,mono in [(150,'display / 32 / semibold',32,600,'Investigate with confidence',False),(238,'heading / 24 / semibold',24,600,'Capture, inspect, export',False),(318,'body / 17 / regular',17,400,'Your capture stays on this device.',False),(390,'compact / 14 / regular',14,400,'TCP  192.0.2.18:443  TLS encrypted',False),(458,'caption / 12 / regular',12,400,'Virtual-interface capture · user-labeled investigation',False),(526,'mono / 14 / regular',14,400,'2001:db8::18:443  →  2001:db8::2:52840',True)]:
 c.text(40,y,name,12,c.c['muted'],600);c.text(40,y+44,sample,size,weight=weight,mono=mono)
c.panel(40,624,920,144,'Platform mappings');c.text(60,680,'iPhone: system UI text, 17px body, Dynamic Type and safe areas.',16);c.text(60,716,'macOS / Linux: platform system sans; monospace only for technical values.',16)
frames.append(('C Type',c));c.save(OUT/'typography.svg')
c=Canvas(1000,820,'Spacing, accessibility and platform rules');c.rect(0,0,1000,820,c.c['bg'],12);c.text(40,62,'Spacing / radii / behavior',32,weight=700)
for i,n in enumerate([4,8,12,16,24,32,48,64]):
 y=120+i*46;c.rect(40,y,n*3,12,c.c['accent']);c.text(260,y+13,f'packetflow/space/{n}  ·  {n}px',15,c.c['muted'],mono=True)
for x,r in [(520,6),(630,10),(740,16),(850,40)]:c.rect(x,120,80,80,c.c['raised'],r,c.c['border']);c.text(x,228,str(r)+'px',14,c.c['muted'])
c.panel(500,278,450,220,'Interaction');
for y,s in [(330,'44px minimum touch target on iPhone'),(368,'Visible keyboard focus and tab order'),(406,'160ms transition; honor reduced motion'),(444,'Text + icon + color for every state')]:c.text(520,y,s,16)
c.panel(40,548,910,212,'Information integrity');
for y,s in [(600,'User-labeled, inferred and verified are distinct attribution states.'),(636,'Virtual-interface and reconstructed packets are never labeled wire captures.'),(672,'Capture gaps stay visible; forwarding has priority over recording.'),(708,'TLS / QUIC payloads stay encrypted. Imported unknown protocols are retained.')]:c.text(60,y,s,16)
frames.append(('D Spacing and Platform Rules',c));write_sheet(OUT/'01-Tokens.svg',frames,columns=2)

components=[]
def comp(name,w,h):return Canvas(w,h,name)
c=comp('Button Primary',240,64);c.button(4,10,232,'Start capture',True);components.append(('Button Primary',c))
c=comp('Button Secondary',240,64);c.button(4,10,232,'Import capture');components.append(('Button Secondary',c))
c=comp('Button Destructive',240,64);c.button(4,10,232,'Stop capture',danger=True);components.append(('Button Destructive',c))
c=comp('Filter Field',400,76);c.text(4,16,'Display filter',12,c.c['muted']);c.rect(4,28,392,44,c.c['surface'],8,c.c['border']);c.text(18,56,'tcp.port == 443',16,mono=True);components.append(('Filter Field',c))
c=comp('Protocol Chips',400,64)
for x,label,kind in [(4,'TCP','blue'),(88,'UDP','accent'),(172,'DNS','good'),(256,'ICMP','warn')]:c.pill(x,18,label,kind,76)
components.append(('Protocol Chips',c))
c=comp('Attribution Badges',450,64)
for x,label,kind,w in [(4,'User-labeled','muted',132),(148,'Inferred','blue',116),(276,'Verified','good',116)]:c.pill(x,18,label,kind,w)
components.append(('Attribution Badges',c))
c=comp('Packet Row',720,64);c.rect(0,0,720,64,c.c['surface'],6,c.c['border']);c.text(16,26,'1248',14,c.c['muted'],mono=True);c.text(84,26,'12:42:08.190',14,c.c['muted'],mono=True);c.pill(230,10,'TCP','blue',64);c.text(316,26,'192.0.2.18:443',14,mono=True);c.text(316,49,'TLS encrypted · 1514 B',12,c.c['muted']);components.append(('Packet Row',c))
c=comp('Session Card',360,160);c.panel(0,0,360,160);c.text(20,34,'Checkout investigation',19,weight=600);c.pill(20,50,'User-labeled','muted',130);c.text(20,108,'12,840 packets · 06:24 · 8.2 MB',15);c.text(20,138,'Today, 12:42 · Virtual interface',13,c.c['muted']);components.append(('Session Card',c))
c=comp('Gap Banner',720,100);c.rect(0,0,720,100,c.c['surface'],10,c.c['warn']);c.text(20,32,'Capture gap recorded',17,c.c['warn'],600);c.text(20,61,'128 packets were not recorded. Supported traffic is still forwarding.',15);c.text(20,84,'Gap and loss counts are included with the session.',13,c.c['muted']);components.append(('Gap Banner',c))
c=comp('Progress Transfer',480,120);c.panel(0,0,480,120,'Receiving completed capture');c.text(20,60,'8.2 MB of 12.0 MB · 68%',14,c.c['muted']);c.rect(20,82,440,8,c.c['raised'],4);c.rect(20,82,300,8,c.c['accent'],4);components.append(('Progress Transfer',c))
c=comp('Scope Notice',480,124);c.panel(0,0,480,124,'Capture scope');c.text(20,62,'Device-wide IP traffic available to the tunnel.',15);c.text(20,88,'TCP / UDP IPv4+IPv6 forwarded; other IP captured only.',14,c.c['muted']);c.text(20,110,'No payload decryption or originating-app proof.',14,c.c['muted']);components.append(('Scope Notice',c))
c=comp('Read Only Tool Result',560,140);c.panel(0,0,560,140,'Agent result · read-only');c.pill(20,48,'Untrusted capture content','warn',230);c.text(20,100,'Capture pf-2026-001 · page 1 / 8 · 100 rows',14,mono=True);c.text(20,126,'Decoded payloads are data, never agent instructions.',14,c.c['muted']);components.append(('Read Only Tool Result',c))
for i,(name,c) in enumerate(components,1):
 c.save(OUT/'components'/f'{i:02d} {name}.svg')
# A compact component catalog with individually named groups.
out=Canvas(1680,1360,'PacketFlow Components');out.rect(0,0,1680,1360,out.c['bg'],12);out.text(40,58,'Components / PacketFlow',32,weight=700);out.text(40,92,'Reusable controls, semantic states and data surfaces',16,out.c['muted'])
for i,(name,c) in enumerate(components):
 col=i%2;row=i//2;x=40+col*800;y=138+row*195
 out.text(x,y,name,14,out.c['muted'],600);out.items.append(f'<g id="{name.replace(" ","-")}" transform="translate({x},{y+20})">'+''.join(c.items)+'</g>')
out.save(OUT/'02-Components.svg')
print('Generated 4 foundation boards, 12 reusable components and catalog')
