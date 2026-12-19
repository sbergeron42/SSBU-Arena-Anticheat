//! Observational draft: copies vanilla UI/received fields; never changes game rules or packets.
#![feature(proc_macro_hygiene)]
mod model;
mod search;
mod view;
mod layout;
mod card;
#[cfg(feature="lab")]
mod lab;
mod pins;

use model::{Observation,State};
use skyline::hooks::{getRegionAddress,InlineCtx,Region};
use std::ffi::CStr;
use std::io::Write;
use std::sync::{Mutex,OnceLock};
use std::sync::atomic::{AtomicBool,AtomicU64,AtomicUsize,Ordering};
use std::time::{Duration,Instant};

const DIR:&str="sd:/ultimate/arena-anticheat";
static STATE:Mutex<State>=Mutex::new(State::EMPTY);
static START:OnceLock<Instant>=OnceLock::new();
static BASE:AtomicUsize=AtomicUsize::new(0);
static ENABLED:AtomicBool=AtomicBool::new(false);
static DROPPED:AtomicU64=AtomicU64::new(0);
static LOG:Mutex<Vec<String>>=Mutex::new(Vec::new());
static ROOM_CALLS:AtomicU64=AtomicU64::new(0);
static ROOM_PTR:AtomicUsize=AtomicUsize::new(0);
static ROOM_WORD:AtomicU64=AtomicU64::new(0);
static ROOM_READABLE:AtomicBool=AtomicBool::new(false);

#[macro_export]
macro_rules! log {($($arg:tt)*)=>{$crate::log_message(format!($($arg)*))};}
/// Queued: the card logs on the game's own thread, which must not wait for the SD card. `worker` writes it.
fn log_message(s:String){if let Ok(mut l)=LOG.lock(){if l.len()<500{l.push(format!("{} {s}",now()));}}}
fn flush_log(){
    let lines=LOG.lock().map(|mut l|std::mem::take(&mut *l)).unwrap_or_default();if lines.is_empty(){return;}
    let _=std::fs::create_dir_all(DIR);
    if let Ok(mut f)=std::fs::OpenOptions::new().create(true).append(true).open(format!("{DIR}/arena-anticheat.log")){let _=writeln!(f,"{}",lines.join("\n"));}
}
fn now()->u64 {START.get().map(|t|t.elapsed().as_millis() as u64).unwrap_or(0)}
fn base()->usize {BASE.load(Ordering::Relaxed)}
unsafe fn rd<T:Copy>(p:usize)->T {(p as *const T).read_unaligned()}

// Horizon QueryMemory (svc 0x6), ABI verified against switchbrew/libnx svc.s and svc.h.
// This checks mappings, not object lifetime; sampled chains are checked again before publication.
unsafe fn readable(p:usize,n:usize)->bool {
    if p<0x10000 || n==0 || n>0x30000 || p.checked_add(n).map_or(true,|e|e>=(1usize<<39)){return false;}
    let (result,info)=query_memory(p);
    result as u32==0 && info[3]&1!=0 && p as u64>=info[0] && (p+n) as u64<=info[0].saturating_add(info[1])
}
unsafe fn query_memory(p:usize)->(u64,[u64;8]) {
    let mut info=[0u64;8];let mut result=info.as_mut_ptr() as u64;
    // Horizon clears caller-saved registers on return. Declare the complete
    // call clobber set so LLVM does not keep pointers in those registers.
    core::arch::asm!("svc 0x6",inout("x0")result,in("x2")p,clobber_abi("C"),options(nostack));
    (result,info)
}
unsafe fn pointer(p:usize)->Option<usize>{if !readable(p,8){return None;}let q=rd::<usize>(p);if q&7==0&&readable(q,8){Some(q)}else{None}}
unsafe fn session()->Option<usize>{pointer(pointer(pointer(base()+0x52c4c58)?+8)?+0x88)}
fn arena()->bool {base()!=0 && unsafe{rd::<u32>(base()+0x53050f0)&0xffffff00==0x07010200}}
// Same count used by app::fighter::get_fighter_entry_count (13.0.5 +0x15ce4d0).
// Entries exist before GO and remain through battle/results; do not use ready_go,
// which would make the panel reappear during countdowns or after the final KO.
unsafe fn fighter_count()->Option<u32>{
    if base()==0{return None;}
    let manager=pointer(base()+0x52b94f8)?;
    let entries=pointer(manager)?;
    if !readable(entries+0xa0,4){return None;}
    let count=(entries as *const u8).add(0xa0).cast::<u32>().read_volatile();
    if pointer(base()+0x52b94f8)!=Some(manager)||pointer(manager)!=Some(entries){return None;}
    Some(count)
}
/// This console's place in the room.
unsafe fn own_station()->Option<usize>{
    let p=session()?;if !readable(p+0x9ff8,0x800){return None;}
    let key=rd::<u64>(p+0x9ff8);if key==0{return None;}
    (0..16).find(|i|rd::<u64>(p+0xa010+i*0x78+8)==key)
}
fn update(f:impl FnOnce(&mut State)) {
    if let Ok(mut s)=STATE.try_lock(){f(&mut s);}else{DROPPED.fetch_add(1,Ordering::Relaxed);}
}

// x3 already contains the five UTF-16 Arena ID characters at this instruction.
// The Online Deluxe text hook is at +0x1887b1c, outside this hook's preimage.
#[skyline::hook(offset=0x1887b0c,inline)]
unsafe fn room_enter(ctx:&InlineCtx){
    let p=ctx.registers[3].x() as usize;
    ROOM_PTR.store(p,Ordering::Relaxed);
    ROOM_CALLS.fetch_add(1,Ordering::Relaxed);
    ROOM_READABLE.store(readable(p,10),Ordering::Relaxed);
    if readable(p,10){ROOM_WORD.store(rd::<u64>(p),Ordering::Relaxed);}
    if readable(p,10){let id=rd::<[u16;5]>(p);if id.iter().all(|c|(*c>=48&&*c<=57)||(*c>=65&&*c<=90)){update(|s|s.enter(id));}}
}
// Arena-menu constructor, after the existing Online Deluxe hook at +0x22d9b50.
#[skyline::hook(offset=0x22d9b64,inline)]
unsafe fn arena_menu(_ctx:&InlineCtx){update(|s|s.leave());}

#[skyline::hook(offset=0x1c2a840,inline)]
unsafe fn pool_open(ctx:&InlineCtx){
    if !arena() || ctx.registers[2].w()&1!=0{return;}
    let p=ctx.registers[1].x() as usize;
    if !readable(p,16){return;}
    let mask=u128::from_le_bytes(rd::<[u8;16]>(p));
    update(|s|if s.active{s.pool_count+=1;s.revision+=1;if !s.pool_live{s.pool=Some(mask);s.pool_at=now();}});
}

#[skyline::hook(offset=0x16f03b0,inline)]
unsafe fn stage_received(ctx:&InlineCtx){
    if !arena() || ctx.registers[2].w()&0xffff!=0xb5{return;}
    let desc=ctx.registers[3].x() as usize;
    if !readable(desc,16) || rd::<u32>(desc)!=0x110{return;}
    let p=rd::<usize>(desc+8);if !readable(p,0x110){return;}
    let station=rd::<u8>(p+0x108) as usize;let slot=rd::<u8>(p+0x109) as usize;
    if station>=16 || slot>=3{return;}
    let table=ctx.registers[0].x() as usize;
    let member=table+station*0x78;
    if !readable(member,0x78){return;}
    let key=rd::<u64>(member+8);let name=rd::<[u16;12]>(member+0x38);
    let value=Observation{original:rd(p),secondary:rd(p+8),form:rd(p+16),at:now(),sequence:0};
    update(|s|{s.member(station,key,name);s.receive(station,slot,value);});
}

unsafe fn refresh_members(){
    let generation=STATE.try_lock().ok().and_then(|s|if s.active{Some(s.generation)}else{None});
    let Some(generation)=generation else{return;};
    if !arena(){update(|s|s.leave());return;}
    let Some(p)=session() else{return;};
    if !readable(p+0x9ff8,0x800){return;}
    let bits=rd::<u32>(p+0xa000)&0xffff;
    // Vanilla room-details Stage label: session+0x9ce6 -> parameter+0x78.
    let mode=if readable(p+0x9ce6,1){Some(rd::<u8>(p+0x9ce6))}else{None};
    // Vanilla Arena rules-scene setup (13.0.5 +0x2375090) copies this
    // resident mask into MeleeRuleSceneParameter before any pool viewer exists.
    let pool=if readable(p+0x9d18,16){Some(rd::<[u8;16]>(p+0x9d18))}else{None};
    let mut entries=[(0u64,[0u16;12]);16];
    for i in 0..16 {if bits&(1<<i)!=0 {entries[i]=(rd(p+0xa010+i*0x78+8),rd(p+0xa010+i*0x78+0x38));}}
    let pool=pool.filter(|raw|*raw==rd::<[u8;16]>(p+0x9d18));
    if session()!=Some(p)||rd::<u32>(p+0xa000)&0xffff!=bits{return;}
    update(|s|{
        if !s.active||s.generation!=generation{return;}
        // The Arena-menu object is reused on leave, so its constructor alone
        // cannot clear a room. An empty session table invalidates all receipts.
        if bits==0 {s.leave();return;}
        s.member_bits=bits;s.sample_at=now();
        if let Some(raw)=mode{s.observe_mode(raw);}
        if let Some(raw)=pool{s.sample_pool(u128::from_le_bytes(raw),now());}
        for(i,(key,name)) in entries.into_iter().enumerate(){s.member(i,key,name);}
    });
}

fn worker(){
    std::thread::sleep(Duration::from_secs(4));
    let mut last_revision=u64::MAX;
    let mut last_room_calls=0;
    let mut last_fighters=None;
    loop {
        let calls=ROOM_CALLS.load(Ordering::Relaxed);
        if calls!=last_room_calls {log!("room hook calls={calls} pointer={:x} readable={} word={:016x}",ROOM_PTR.load(Ordering::Relaxed),ROOM_READABLE.load(Ordering::Relaxed),ROOM_WORD.load(Ordering::Relaxed));last_room_calls=calls;}
        if ENABLED.load(Ordering::Relaxed){unsafe{refresh_members();}}
        let fighters=unsafe{fighter_count()};
        if last_fighters!=fighters{
            if arena(){log!("fighters {last_fighters:?} -> {fighters:?}");}
            last_fighters=fighters;
        }
        #[cfg(feature="lab")]
        lab::read(DIR);
        let snapshot=STATE.try_lock().map(|s|*s).ok();
        if let Some(s)=snapshot {
            let text=view::describe(&view::card(&s,now(),None));
            if s.revision!=last_revision {
                log!("generation={} revision={} active={} mode={:?} pool_reads={} received={} members={:x}\n{}",s.generation,s.revision,s.active,s.mode,s.pool_count,s.receive_count,s.member_bits,text);
                for(i,m) in s.members.iter().enumerate(){for(j,o) in m.choices.iter().enumerate(){if o.sequence>0{log!("observation station={i} slot={j} sequence={} original={:016x} secondary={:016x} form={} received_ms={}",o.sequence,o.original,o.secondary,o.form,o.at);}}}
                last_revision=s.revision;
                let _=std::fs::write(format!("{DIR}/status.txt"),text);
            }
        }
        flush_log();
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[skyline::main(name="ssbu_arena_anticheat")]
pub fn main(){
    let _=START.set(Instant::now());BASE.store(unsafe{getRegionAddress(Region::Text) as usize},Ordering::Relaxed);
    let mut version=skyline::nn::oe::DisplayVersion{name:[0;16]};
    unsafe{skyline::nn::oe::GetDisplayVersion(&mut version);}
    let version=unsafe{CStr::from_ptr(version.name.as_ptr() as *const i8)}.to_string_lossy();
    log!("Arena Anticheat {} starting; game {version}", env!("CARGO_PKG_VERSION"));
    if version!="13.0.5" {log!("Unsupported game: no hooks installed");flush_log();return;}
    for (off,pin) in pins::PINS.iter().chain(pins::CALLED) {
        if unsafe{rd::<[u8;16]>(base()+off)}!=*pin {log!("Hook preimage mismatch at {off:x}; no hooks installed");flush_log();return;}
    }
    skyline::install_hooks!(room_enter,arena_menu,pool_open,stage_received,card::archive_loaded,card::lobby_update);
    // Existing lobby features stay available if another mod owns the search UI.
    if pins::SEARCH.iter().all(|(off,pin)|unsafe{rd::<[u8;16]>(base()+off)}==*pin) {
        skyline::install_hooks!(search::display::rule,search::display::rule_alt);
        log!("Team Attack search labels installed");
    } else {log!("Search UI differs; Team Attack labels disabled");}
    ENABLED.store(true,Ordering::Relaxed);
    log!("Hooks installed");
    let _=std::thread::Builder::new().name("arena-anticheat".into()).stack_size(0x40000).spawn(worker);
}
