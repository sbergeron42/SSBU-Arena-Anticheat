//! Test builds only: `lab.txt` beside the log forces what one or two consoles can't produce. Words: big, missing, extra.
use std::sync::atomic::{AtomicU8,Ordering};
static WORDS:AtomicU8=AtomicU8::new(0);
pub fn read(dir:&str){
    let t=std::fs::read_to_string(format!("{dir}/lab.txt")).unwrap_or_default();
    WORDS.store(["big","missing","extra"].iter().enumerate().fold(0,|v,(i,w)|v|(t.contains(w) as u8)<<i),Ordering::Relaxed);
}
pub fn force(c:&mut crate::view::Card){
    use crate::view::Tone;let w=WORDS.load(Ordering::Relaxed);
    if w&1!=0{c.corner_taken=true;}
    if w&2!=0{c.head="7/8 legal".into();c.tone=Tone::Warning;c.note="Hollow Bastion is off".into();c.strip=Some([true,true,true,true,true,true,true,false]);}
    if w&4!=0{c.head="107 extra stages on".into();c.tone=Tone::Bad;c.note.clear();c.strip=None;}
}
