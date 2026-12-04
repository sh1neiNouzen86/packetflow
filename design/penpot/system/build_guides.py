from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from renderkit import Canvas,write_sheet
OUT=Path(__file__).resolve().parent
c=Canvas(1440,1120,'PacketFlow design map');c.rect(0,0,1440,1120,c.c['bg'],16)
c.text(48,72,'PacketFlow',44,weight=700);c.text(48,112,'Capture locally. Investigate clearly. Carry your files anywhere.',22,c.c['muted'])
c.pill(48,144,'V1 DESIGN CONCEPTS','accent',230);c.pill(298,144,'Synthetic sample data','muted',240)
for x,title,lines in [(48,'Design System',['01 Tokens · dark / light colors, type, spacing','02 Components · reusable controls and data surfaces','10 Patterns · interaction, dialogs and accessibility']), (744,'Platform mockups',['Feed · iPhone · capture, inspection, export, recovery','Host · macOS + Linux · library, analysis, automation','Settings · pairing permissions, storage and helpers'])]:
 c.panel(x,210,648,176,title)
 for i,s in enumerate(lines):c.text(x+20,274+i*32,s,17)
c.text(48,448,'Primary journeys',28,weight=600)
journeys=[('Standalone Feed',['Define investigation','Capture available IP','Inspect / filter','Files / share sheet']),('Standalone Host',['Import or interface capture','Inspect / TShark','Filtered export','Agent tools / Rune']),('Optional live pairing',['Discover / scan Host QR','Verify and grant control','Mirror with sequences','Reconcile completed file'])]
for row,(label,steps) in enumerate(journeys):
 y=490+row*128;c.text(48,y,label,17,c.c['muted'],600)
 for i,s in enumerate(steps):
  x=48+i*346;c.rect(x,y+20,314,64,c.c['surface'],10,c.c['border']);c.text(x+16,y+58,s,16,weight=600)
  if i<3:c.text(x+322,y+58,'→',20,c.c['accent'])
c.panel(48,902,1344,166,'Reading this design')
for i,s in enumerate(['Mockups specify intended behavior; they do not establish implemented capture or measured UI performance.','App labels remain user-labeled, inferred or verified with evidence. TLS / QUIC payloads remain encrypted.','Feed keeps supported forwarding independent of Host. Capture gaps remain visible in files and UI.','Shared library text styles use Inter + JetBrains Mono; portable SVG text uses Arial / monospace fallbacks.']):c.text(68,964+i*26,s,16,c.c['muted'])
c.save(OUT/'00-Overview.svg')
frames=[]
c=Canvas(1200,820,'Controls and states');c.rect(0,0,1200,820,c.c['bg'],12);c.text(40,64,'Controls / states',32,weight=600)
for x,name in [(40,'Default'),(330,'Focus'),(620,'Disabled')]:c.text(x,120,name,15,c.c['muted']);c.button(x,142,240,'Start capture',True)
c.rect(326,138,248,52,'none',11,c.c['accent'],2);c.rect(620,142,240,44,c.c['raised'],8,c.c['border']);c.text(638,170,'Start capture',16,c.c['muted'],600)
c.text(40,240,'Filter · invalid value',18,weight=600);c.rect(40,264,720,52,c.c['surface'],8,c.c['bad']);c.text(58,297,'Port: 70000',16);c.text(40,346,'Enter a port from 0 to 65535. Existing filter stays applied.',16,c.c['bad'])
c.text(40,404,'Selection · labels explain the state',18,weight=600)
for x,label,selected in [(40,'All',True),(180,'Saved',False),(320,'Live',False)]:c.pill(x,432,label,'accent' if selected else 'muted',120)
c.rect(40,510,28,28,c.c['accent'],6);c.text(46,531,'✓',20,c.c['bg'],600);c.text(86,532,'Include analysis notes',17)
c.rect(40,568,56,32,c.c['accent'],16);c.circle(80,584,12,c.c['bg']);c.text(118,591,'Host session control · allowed',17)
c.rect(40,628,56,32,c.c['raised'],16,c.c['border']);c.circle(56,644,12,c.c['muted']);c.text(118,651,'Rune scripts · disabled',17)
c.text(40,744,'Touch: 44pt minimum target. Keyboard: visible focus. Reduced motion: no required animation.',16,c.c['muted']);frames.append(('A Controls and states',c))
c=Canvas(1200,820,'Data surfaces');c.rect(0,0,1200,820,c.c['bg'],12);c.text(40,64,'Data surfaces / status',32,weight=600)
c.panel(40,110,1120,174,'Packet table')
for x,s in [(60,'No.'),(160,'Time'),(360,'Protocol'),(540,'Source'),(890,'Length')]:c.text(x,172,s,14,c.c['muted'],600)
c.line(60,190,1136,190)
for x,s in [(60,'482'),(160,'09:41:02.104'),(360,'TCP / TLS'),(540,'2001:db8::18:443'),(890,'1,240 B')]:c.text(x,222,s,16,mono=True)
c.pill(60,242,'Selected','accent',120);c.text(200,263,'Arrow keys navigate; Enter opens details; Copy preserves technical values.',14,c.c['muted'])
for y,title,body,color in [(330,'Loading summary','Background analysis · cancel remains available.','accent'),(436,'No packets match','Clear filters or widen the time window. Original capture remains intact.','muted'),(542,'Capture gap recorded','38 copies not recorded. Supported traffic continues forwarding.','warn'),(648,'Attribution: inferred','Endpoint and time-window correlation. Shared hosts may belong to other apps.','blue')]:
 c.panel(40,y,1120,88);c.text(60,y+32,title,18,c.c[color],600);c.text(60,y+62,body,16,c.c['muted'])
frames.append(('B Data surfaces and status',c))
c=Canvas(1200,820,'Confirmation dialogs');c.rect(0,0,1200,820,c.c['bg'],12);c.text(40,64,'Dialogs / deliberate actions',32,weight=600)
c.panel(40,120,528,330,'Delete local session?');c.text(60,184,'Morning commute · 4.2 MB',20,weight=600)
for i,s in enumerate(['This removes the capture and local analysis notes.','Previously exported copies are kept.','Export first if you need a portable copy.']):c.text(60,232+i*34,s,16,c.c['muted'])
c.button(60,362,190,'Keep session');c.button(270,362,270,'Delete session',danger=True)
c.panel(620,120,540,330,'Revoke Host control?');c.text(640,184,'MacBook · paired device',20,weight=600)
for i,s in enumerate(['Host will no longer start or stop your capture.','Feed keeps supported forwarding and local capture.','Unpair separately to remove this paired credential.']):c.text(640,232+i*34,s,16,c.c['muted'])
c.button(640,362,198,'Keep permission');c.button(858,362,278,'Revoke control',danger=True)
c.panel(40,508,1120,238,'Error messages retain the next useful action')
for y,s in [(570,'Export could not be saved. The original session is unchanged.'),(610,'Choose a different location or try again. Keep the attempted format and filter.'),(650,'Destructive actions name the affected capture and require a deliberate confirmation.'),(690,'Use platform dialogs for Files, share sheets, camera permission and OS authorization.')]:c.text(60,y,s,17,c.c['muted'])
frames.append(('C Dialogs and error recovery',c))
c=Canvas(1200,820,'Platform and accessibility');c.rect(0,0,1200,820,c.c['bg'],12);c.text(40,64,'Platform / accessibility rules',32,weight=600)
for x,title,lines in [(40,'Feed · iPhone',['390 × 844 reference viewport','Safe areas and Dynamic Type respected','Capture / Sessions / Host navigation','Files + system share sheet for exchange','Label recording and forwarding separately']), (620,'Host · macOS and Linux',['1600 × 1000 reference viewport','Native platform window controls','Resizable table and details surfaces','Background work with bounded queues','UI, dissection and MCP stay unprivileged'])]:
 c.panel(x,120,540,320,title)
 for i,s in enumerate(lines):c.text(x+20,190+i*42,s,18,c.c['muted'])
c.panel(40,488,1120,250,'Review at implementation')
for y,s in [(552,'Every state has a text label; color alone carries no required information.'),(592,'Test VoiceOver, keyboard navigation, zoomed text, reduced motion and light / dark themes.'),(632,'Keep addresses and packet bytes selectable. Keep attribution evidence beside uncertain labels.'),(672,'Measure the 10,000-row list on a physical iPhone; smooth 60 Hz is a target, not a result.'),(712,'Contrast ratios in the repository are token-pair calculations, not a whole-screen accessibility audit.')]:c.text(60,y,s,17,c.c['muted'])
frames.append(('D Platform and accessibility',c));write_sheet(OUT/'10-Patterns.svg',frames,columns=2)
print('Generated overview and 4 interaction-pattern boards')
