"""Editable SVG primitives for PacketFlow Penpot mockups; no service/API access."""
from pathlib import Path
from html import escape
import re
DARK=dict(bg='#141415',surface='#1C1C1F',raised='#242428',border='#2A2A2D',text='#EDEDED',muted='#A2A2AD',accent='#5EEAD4',good='#4AC48F',warn='#E9A23B',bad='#F06A73',blue='#8CA8FF')
LIGHT=dict(bg='#F5F6F8',surface='#FFFFFF',raised='#EEF1F6',border='#DCE1E8',text='#17212E',muted='#5D6B7A',accent='#0F766E',good='#18794E',warn='#946000',bad='#C03543',blue='#355CCE')
FONT='Arial, sans-serif'
MONO='monospace'
def ident(s):return re.sub('[^a-zA-Z0-9_-]+','-',s).strip('-')
class Canvas:
 def __init__(self,w,h,title='',theme='dark'):
  self.w,self.h,self.title=w,h,title;self.c=DARK if theme=='dark' else LIGHT;self.items=[]
 def rect(self,x,y,w,h,fill=None,r=0,stroke=None,sw=1,name=''):
  self.items.append(f'<rect id="{ident(name)}" x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill or self.c["surface"]}"'+(f' stroke="{stroke}" stroke-width="{sw}"' if stroke else '')+'/>');return self
 def text(self,x,y,s,size=16,fill=None,weight=400,mono=False,name=''):
  self.items.append(f'<text id="{ident(name or str(s))}" x="{x}" y="{y}" font-family="{MONO if mono else FONT}" font-size="{size}" font-weight="{weight}" fill="{fill or self.c["text"]}">{escape(str(s))}</text>');return self
 def line(self,x1,y1,x2,y2,color=None,sw=1):
  self.items.append(f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{color or self.c["border"]}" stroke-width="{sw}"/>');return self
 def circle(self,x,y,r,fill):self.items.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{fill}"/>');return self
 def button(self,x,y,w,label,primary=False,h=44,danger=False):
  fill=self.c['text'] if primary else self.c['raised'];ink=self.c['bg'] if primary else self.c['text']
  if danger:fill=self.c['bad'];ink=self.c['bg']
  self.rect(x,y,w,h,fill,8, None if primary else self.c['border']);self.text(x+16,y+h/2+5,label,15,ink,600);return self
 def pill(self,x,y,label,kind='accent',w=None):
  w=w or max(64,len(label)*7+20);self.rect(x,y,w,26,self.c['raised'],13,self.c['border']);self.text(x+10,y+18,label,12,self.c.get(kind,kind),600);return self
 def panel(self,x,y,w,h,title=None):
  self.rect(x,y,w,h,self.c['surface'],12,self.c['border'])
  if title:self.text(x+20,y+30,title,16,weight=600)
  return self
 def phone(self,title,subtitle='',active='Sessions'):
  self.rect(0,0,self.w,self.h,self.c['bg'],28,self.c['border']);self.text(26,29,'9:41',14,weight=600);self.text(292,29,'5G  100%',12)
  self.text(24,78,'PacketFlow Feed',13,self.c['muted'],600);self.text(24,113,title,27,weight=700)
  if subtitle:self.text(24,137,subtitle,13,self.c['muted'])
  self.rect(0,764,390,80,self.c['surface']);self.line(0,764,390,764)
  for x,label in [(38,'Capture'),(156,'Sessions'),(291,'Host')]:
   self.circle(x+20,787,5,self.c['accent'] if active==label else self.c['muted']);self.text(x,813,label,12,self.c['accent'] if active==label else self.c['muted'])
  self.rect(135,831,120,4,self.c['text'],2);return self
 def desktop(self,title,platform='macOS',subtitle='',active='Sessions'):
  self.rect(0,0,self.w,self.h,self.c['bg'],12,self.c['border']);self.rect(0,0,self.w,38,self.c['surface'])
  if platform=='macOS':
   for x,color in [(20,'#F06A73'),(40,'#E9A23B'),(60,'#4AC48F')]:self.circle(x,19,6,color)
  else:self.text(self.w-110,25,'−   □   ×',17,self.c['muted'])
  self.text(self.w/2-70,25,'PacketFlow Host',13,self.c['muted']);self.line(0,38,self.w,38);self.line(216,38,216,self.h)
  self.text(24,82,'PacketFlow',22,weight=700);self.text(24,105,'HOST  /  LOCAL FIRST',10,self.c['muted'],600)
  labels=['Sessions','Import capture','Live capture','Paired devices','Automations','Agent tools','Settings']
  for i,label in enumerate(labels):
   y=146+i*52
   if active==label:self.rect(12,y-23,192,40,self.c['raised'],7)
   self.text(28,y,label,14,self.c['text'] if active==label else self.c['muted'],600 if active==label else 400)
  self.circle(29,self.h-39,4,self.c['good']);self.text(42,self.h-34,'On this device',12,self.c['muted'])
  self.text(248,93,title,30,weight=700)
  if subtitle:self.text(248,122,subtitle,15,self.c['muted'])
  return self
 def save(self,path):
  Path(path).write_text(self.svg());return self
 def svg(self):return f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{self.h}" viewBox="0 0 {self.w} {self.h}"><title>{escape(self.title)}</title>'+''.join(self.items)+'</svg>'
def write_sheet(path,frames,columns=3,gap=64):
 w=max(c.w for _,c in frames);h=max(c.h for _,c in frames);rows=(len(frames)+columns-1)//columns
 out=Canvas(columns*(w+gap)+gap,rows*(h+80+gap)+gap,'PacketFlow design concepts','light');out.rect(0,0,out.w,out.h,'#E8E9EA');out.text(gap,32,'PACKETFLOW  /  DESIGN CONCEPTS  /  SYNTHETIC SAMPLE DATA',14,'#5D6B7A',600)
 for i,(name,c) in enumerate(frames):
  x=gap+(i%columns)*(w+gap);y=gap+(i//columns)*(h+80+gap)+40
  out.text(x,y-16,name,16,'#17212E',600)
  out.items.append(f'<g id="{ident(name)}" transform="translate({x},{y})">'+''.join(c.items)+'</g>')
 out.save(path)
