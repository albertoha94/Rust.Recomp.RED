//! Guest threads as cooperative fibers on the one host thread.
//!
//! The Airplay loader (RE:D) runs the game on its own pthread and talks to the
//! main (UIKit) thread through mutexes, condition variables and Mach
//! semaphores. Every guest thread here is a fiber (Windows' own; made here on
//! Linux and macOS) with its own `Cpu` and guest stack, all on the host's main thread, so GL / SDL / the native
//! layer keep one thread and need no locks. A guest thread runs until it
//! blocks (cond / semaphore wait, contended mutex, sleep, join, run loop);
//! then the next runnable one goes.
//!
//! Guest sync objects are tracked by their guest address (mutexes, conds) or
//! by the id handed out (semaphores); their guest bytes are not used.

use crate::{Cpu, Host};
use std::collections::HashMap;
use std::ffi::c_void;

#[cfg(windows)]
mod fiber {
    use std::ffi::c_void;

    extern "system" {
        fn ConvertThreadToFiber(param: *mut c_void) -> *mut c_void;
        fn CreateFiberEx(
            commit: usize,
            reserve: usize,
            flags: u32,
            start: unsafe extern "system" fn(*mut c_void),
            param: *mut c_void,
        ) -> *mut c_void;
        fn SwitchToFiber(fiber: *mut c_void);
    }

    /// Makes the running host thread a fiber.
    pub unsafe fn of_this_thread() -> *mut c_void {
        ConvertThreadToFiber(std::ptr::null_mut())
    }

    /// A new fiber that calls `start(param)` the first time it gets its turn
    /// (null: no memory for its stack).
    pub unsafe fn create(stack: usize, start: unsafe extern "system" fn(*mut c_void), param: *mut c_void) -> *mut c_void {
        CreateFiberEx(1 << 20, stack, 0, start, param)
    }

    /// Goes on in `to`; returns when something switches back to this one.
    pub unsafe fn switch(_from: *mut *mut c_void, to: *mut c_void) {
        SwitchToFiber(to)
    }
}

/// The same on Linux and macOS, which have no fibers of their own (macOS's
/// ucontext is deprecated): a fiber is its saved stack pointer, with the
/// registers a called function must keep pushed on its stack.
#[cfg(unix)]
mod fiber {
    use std::ffi::c_void;

    // C symbols start with an underscore on macOS.
    #[cfg(target_os = "macos")]
    macro_rules! sym {
        ($s:literal) => {
            concat!("_", $s)
        };
    }
    #[cfg(not(target_os = "macos"))]
    macro_rules! sym {
        ($s:literal) => {
            $s
        };
    }

    // red_fiber_switch(from: *mut sp, to: sp): saves the registers and this
    // stack's pointer in *from, then takes the others from the stack `to`.
    // red_fiber_start: a new fiber's first "return": start(param).
    #[cfg(target_arch = "x86_64")]
    std::arch::global_asm!(
        ".p2align 4",
        concat!(".globl ", sym!("red_fiber_switch")),
        concat!(sym!("red_fiber_switch"), ":"),
        "push rbp",
        "push rbx",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "sub rsp, 8",
        "stmxcsr [rsp]",
        "fnstcw [rsp + 4]",
        "mov [rdi], rsp",
        "mov rsp, rsi",
        "ldmxcsr [rsp]",
        "fldcw [rsp + 4]",
        "add rsp, 8",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbx",
        "pop rbp",
        "ret",
        ".p2align 4",
        concat!(".globl ", sym!("red_fiber_start")),
        concat!(sym!("red_fiber_start"), ":"),
        "mov rdi, r12",
        "xor ebp, ebp",
        "call r13",
        "ud2",
    );
    #[cfg(target_arch = "aarch64")]
    std::arch::global_asm!(
        ".p2align 2",
        concat!(".globl ", sym!("red_fiber_switch")),
        concat!(sym!("red_fiber_switch"), ":"),
        "sub sp, sp, #160",
        "stp x19, x20, [sp]",
        "stp x21, x22, [sp, #16]",
        "stp x23, x24, [sp, #32]",
        "stp x25, x26, [sp, #48]",
        "stp x27, x28, [sp, #64]",
        "stp x29, x30, [sp, #80]",
        "stp d8, d9, [sp, #96]",
        "stp d10, d11, [sp, #112]",
        "stp d12, d13, [sp, #128]",
        "stp d14, d15, [sp, #144]",
        "mov x9, sp",
        "str x9, [x0]",
        "mov sp, x1",
        "ldp x19, x20, [sp]",
        "ldp x21, x22, [sp, #16]",
        "ldp x23, x24, [sp, #32]",
        "ldp x25, x26, [sp, #48]",
        "ldp x27, x28, [sp, #64]",
        "ldp x29, x30, [sp, #80]",
        "ldp d8, d9, [sp, #96]",
        "ldp d10, d11, [sp, #112]",
        "ldp d12, d13, [sp, #128]",
        "ldp d14, d15, [sp, #144]",
        "add sp, sp, #160",
        "ret",
        ".p2align 2",
        concat!(".globl ", sym!("red_fiber_start")),
        concat!(sym!("red_fiber_start"), ":"),
        "mov x0, x19",
        "mov x29, xzr",
        "mov x30, xzr",
        "blr x20",
        "brk #1",
    );

    extern "C" {
        fn red_fiber_switch(from: *mut *mut c_void, to: *mut c_void);
        fn red_fiber_start();
    }

    /// The running host thread as a fiber: `switch` saves its stack pointer
    /// the first time it leaves it. (Not null: null is "not one yet".)
    pub unsafe fn of_this_thread() -> *mut c_void {
        std::ptr::dangling_mut::<u8>() as *mut c_void
    }

    /// See the Windows one. The memory is never given back (a guest thread's
    /// fiber lives as long as the program, as on Windows).
    pub unsafe fn create(stack: usize, start: unsafe extern "system" fn(*mut c_void), param: *mut c_void) -> *mut c_void {
        // 4 KiB pages on most Linux systems, 16 KiB on Apple Silicon.
        let page = libc::sysconf(libc::_SC_PAGESIZE).max(4096) as usize;
        let flags = libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_NORESERVE;
        let p = libc::mmap(std::ptr::null_mut(), stack, libc::PROT_READ | libc::PROT_WRITE, flags, -1, 0);
        if p == libc::MAP_FAILED {
            return std::ptr::null_mut();
        }
        // The lowest page stops a stack that grows too far.
        libc::mprotect(p, page, libc::PROT_NONE);
        let top = (p as usize + stack) & !15;
        // What `red_fiber_switch` takes back from the stack.
        #[cfg(target_arch = "x86_64")]
        {
            // mxcsr and the x87 control word at their defaults, r15, r14,
            // r13, r12, rbx, rbp, then the return address; the stack is a
            // multiple of 16 in red_fiber_start, as its call needs.
            let sp = (top - 64) as *mut u64;
            let frame = [0x1F80 | 0x037F << 32, 0, 0, start as usize as u64, param as u64, 0, 0, red_fiber_start as usize as u64];
            sp.copy_from_nonoverlapping(frame.as_ptr(), 8);
            sp as *mut c_void
        }
        #[cfg(target_arch = "aarch64")]
        {
            // x19, x20 ... x29, x30, d8-d15 (zero: new memory).
            let sp = (top - 160) as *mut u64;
            *sp = param as u64;
            *sp.add(1) = start as usize as u64;
            *sp.add(11) = red_fiber_start as usize as u64;
            sp as *mut c_void
        }
    }

    /// Goes on in `to`; returns when something switches back to this one.
    pub unsafe fn switch(from: *mut *mut c_void, to: *mut c_void) {
        red_fiber_switch(from, to)
    }
}

/// Guest stacks of the extra threads: 1 MiB each, below the host functions.
const THREAD_STACKS: u32 = 0xF100_0000;
const THREAD_STACK_SIZE: u32 = 1 << 20;
/// Host stack of each fiber: the recompiled C nests one host frame per guest
/// call, so give it room.
const FIBER_STACK: usize = 64 << 20;

struct Thread {
    fiber: *mut c_void,
    done: bool,
    /// Its return value (pthread_exit / return from the start routine).
    result: u32,
    /// Start routine and argument (taken when it first runs).
    start: Option<(u32, u32)>,
    stack_top: u32,
    /// pthread_getspecific values by key.
    tls: Vec<u32>,
    /// What it waits for right now (for the end-of-run report).
    pub waiting: String,
}

#[derive(Default)]
struct Mutex {
    owner: Option<usize>,
    count: u32,
}

pub struct Threads {
    list: Vec<Thread>,
    current: usize,
    mutexes: HashMap<u32, Mutex>,
    /// Condition variable -> generation (bumped by signal / broadcast).
    conds: HashMap<u32, u64>,
    /// Semaphore id -> count.
    sems: HashMap<u32, i64>,
    next_sem: u32,
    pub keys: u32,
    /// Times every thread was blocked in a row (then the host sleeps a bit).
    idle_rounds: u32,
}

impl Default for Threads {
    fn default() -> Self {
        Threads {
            list: vec![Thread {
                fiber: std::ptr::null_mut(),
                done: false,
                result: 0,
                start: None,
                stack_top: 0,
                tls: Vec::new(),
                waiting: String::new(),
            }],
            current: 0,
            mutexes: HashMap::new(),
            conds: HashMap::new(),
            sems: HashMap::new(),
            next_sem: 0x5E00,
            keys: 0,
            idle_rounds: 0,
        }
    }
}

fn host() -> &'static mut Host {
    crate::host_mut()
}

/// Id of the running guest thread as the guest sees it (`pthread_t`).
pub fn self_id(h: &Host) -> u32 {
    h.threads.current as u32 + 1
}

pub fn tls_get(h: &Host, key: u32) -> u32 {
    h.threads.list[h.threads.current].tls.get(key as usize).copied().unwrap_or(0)
}

pub fn tls_set(h: &mut Host, key: u32, v: u32) {
    let t = &mut h.threads.list[h.threads.current];
    if t.tls.len() <= key as usize {
        t.tls.resize(key as usize + 1, 0);
    }
    t.tls[key as usize] = v;
}

unsafe extern "system" fn fiber_main(param: *mut c_void) {
    let tid = param as usize;
    let h = host();
    let (entry, arg) = h.threads.list[tid].start.take().unwrap_or((0, 0));
    let mut c = Cpu {
        r: [0; 16],
        n: 0,
        z: 0,
        c: 0,
        v: 0,
        m: h.base,
        budget: i32::MAX,
        halt: 0,
        halt_addr: 0,
        ext: [0; 64],
        fpscr: 0,
    };
    c.r[0] = arg;
    c.r[13] = h.threads.list[tid].stack_top;
    c.r[14] = 0;
    c.r[15] = entry;
    crate::call_guest(&mut c, entry);
    let h = host();
    if c.halt != 0 {
        h.ui.log.push(format!("thread {} stopped: halt {} at {:#x} (lr {:#x})", tid + 1, c.halt, c.halt_addr, c.r[14]));
    } else {
        h.ui.log.push(format!("thread {} returned {:#x}", tid + 1, c.r[0]));
    }
    if !h.threads.list[tid].done {
        h.threads.list[tid].done = true;
        h.threads.list[tid].result = c.r[0];
    }
    loop {
        switch_away(h);
    }
}

/// pthread_create: the new thread runs the next time the creator blocks.
pub fn create(h: &mut Host, entry: u32, arg: u32) -> u32 {
    unsafe {
        if h.threads.list[0].fiber.is_null() {
            h.threads.list[0].fiber = fiber::of_this_thread();
        }
        let tid = h.threads.list.len();
        let stack_top = THREAD_STACKS + tid as u32 * THREAD_STACK_SIZE - 16;
        let fiber = fiber::create(FIBER_STACK, fiber_main, tid as *mut c_void);
        if fiber.is_null() {
            eprintln!("pthread_create: no memory for its stack");
            return 0;
        }
        h.threads.list.push(Thread {
            fiber,
            done: false,
            result: 0,
            start: Some((entry, arg)),
            stack_top,
            tls: Vec::new(),
            waiting: String::new(),
        });
        h.ui.log.push(format!("thread {} created at {entry:#x}", tid + 1));
        tid as u32 + 1
    }
}

/// Lets the next live thread run (round robin); returns when this one is
/// scheduled again.
fn switch_away(h: &mut Host) {
    let n = h.threads.list.len();
    if n < 2 {
        return;
    }
    let me = h.threads.current;
    let mut next = me;
    for k in 1..=n {
        let i = (me + k) % n;
        if !h.threads.list[i].done || i == 0 {
            next = i;
            break;
        }
    }
    if next == me {
        return;
    }
    h.threads.current = next;
    let to = h.threads.list[next].fiber;
    // (The slot is written before anything else runs: the list can't have
    // grown and moved yet.)
    let from: *mut *mut c_void = &mut h.threads.list[me].fiber;
    unsafe { fiber::switch(from, to) };
    // Back on this thread.
    host().threads.current = me;
}

/// Whether a guest thread other than the main one is still running.
pub fn others_alive(h: &Host) -> bool {
    h.threads.list.iter().skip(1).any(|t| !t.done)
}

/// Gives every other thread a turn (the main run loop calls this each pass).
pub fn yield_now(h: &mut Host) {
    switch_away(h);
}

/// Blocks the running thread until `ready` holds or `deadline` (seconds of
/// `h.ui.now()`) passes. Returns whether `ready` held.
fn block_until(h: &mut Host, deadline: Option<f64>, mut ready: impl FnMut(&mut Host) -> bool) -> bool {
    loop {
        if ready(h) {
            h.threads.idle_rounds = 0;
            return true;
        }
        if deadline.is_some_and(|d| h.ui.now() >= d) {
            return false;
        }
        let alone = h.threads.list.iter().enumerate().all(|(i, t)| i == h.threads.current || t.done);
        if alone {
            // Nobody else can make it ready: only time can.
            match deadline {
                Some(d) => std::thread::sleep(std::time::Duration::from_secs_f64((d - h.ui.now()).clamp(0.0, 0.05))),
                None => {
                    eprintln!("thread {} waits forever (no other thread)", h.threads.current + 1);
                    return false;
                }
            }
            continue;
        }
        h.threads.idle_rounds += 1;
        // A whole round with everyone waiting: don't spin the CPU.
        if h.threads.idle_rounds as usize >= h.threads.list.len() * 2 {
            std::thread::sleep(std::time::Duration::from_micros(500));
            h.threads.idle_rounds = 0;
        }
        switch_away(h);
    }
}

pub fn sleep(h: &mut Host, secs: f64) {
    let d = h.ui.now() + secs;
    block_until(h, Some(d), |h| h.ui.now() >= d);
}

pub fn join(h: &mut Host, id: u32) -> u32 {
    let tid = id.wrapping_sub(1) as usize;
    if tid >= h.threads.list.len() || tid == h.threads.current {
        return 0;
    }
    block_until(h, None, |h| h.threads.list[tid].done);
    h.threads.list[tid].result
}

/// pthread_exit: never returns.
pub fn exit(h: &mut Host, value: u32) {
    let me = h.threads.current;
    if me == 0 {
        eprintln!("pthread_exit on the main thread");
        std::process::exit(0);
    }
    h.threads.list[me].done = true;
    h.threads.list[me].result = value;
    loop {
        switch_away(h);
    }
}

pub fn mutex_lock(h: &mut Host, m: u32, try_only: bool) -> u32 {
    let me = h.threads.current;
    let free = |h: &mut Host| {
        let x = h.threads.mutexes.entry(m).or_default();
        x.owner.is_none() || x.owner == Some(me)
    };
    if !free(h) {
        if try_only {
            return 16; // EBUSY
        }
        block_until(h, None, free);
    }
    let x = h.threads.mutexes.entry(m).or_default();
    x.owner = Some(me);
    x.count += 1;
    0
}

pub fn mutex_unlock(h: &mut Host, m: u32) -> u32 {
    let x = h.threads.mutexes.entry(m).or_default();
    if x.count > 0 {
        x.count -= 1;
    }
    if x.count == 0 {
        x.owner = None;
    }
    0
}

/// pthread_cond_wait / timedwait. `deadline` in `h.ui.now()` seconds.
/// Returns 0, or 60 (ETIMEDOUT).
pub fn cond_wait(h: &mut Host, cv: u32, m: u32, deadline: Option<f64>) -> u32 {
    let gen = *h.threads.conds.entry(cv).or_default();
    // Release the mutex completely (it may be recursive), then take it back.
    let me = h.threads.current;
    let held = h.threads.mutexes.get(&m).filter(|x| x.owner == Some(me)).map_or(0, |x| x.count);
    if let Some(x) = h.threads.mutexes.get_mut(&m) {
        if x.owner == Some(me) {
            x.owner = None;
            x.count = 0;
        }
    }
    let signalled = block_until(h, deadline, |h| h.threads.conds.get(&cv).copied().unwrap_or(0) != gen);
    block_until(h, None, |h| {
        let x = h.threads.mutexes.entry(m).or_default();
        x.owner.is_none() || x.owner == Some(me)
    });
    if held > 0 {
        let x = h.threads.mutexes.entry(m).or_default();
        x.owner = Some(me);
        x.count = held;
    }
    if signalled {
        0
    } else {
        60
    }
}

pub fn cond_signal(h: &mut Host, cv: u32) -> u32 {
    *h.threads.conds.entry(cv).or_default() += 1;
    0
}

pub fn sem_create(h: &mut Host, value: i64) -> u32 {
    let id = h.threads.next_sem;
    h.threads.next_sem += 1;
    h.threads.sems.insert(id, value);
    id
}

pub fn sem_signal(h: &mut Host, id: u32) -> u32 {
    *h.threads.sems.entry(id).or_default() += 1;
    0
}

pub fn sem_wait(h: &mut Host, id: u32, deadline: Option<f64>) -> u32 {
    let ok = block_until(h, deadline, |h| h.threads.sems.get(&id).copied().unwrap_or(0) > 0);
    if ok {
        *h.threads.sems.entry(id).or_default() -= 1;
        0
    } else {
        49 // KERN_OPERATION_TIMED_OUT
    }
}

/// Native versions of the pthread / Mach semaphore calls. `c` is the calling
/// thread's CPU.
/// One line per thread: what it is waiting for.
pub fn report(h: &Host) -> Vec<String> {
    h.threads
        .list
        .iter()
        .enumerate()
        .map(|(i, t)| {
            format!(
                "thread {}: {}",
                i + 1,
                if t.done { "finished".to_string() } else if t.waiting.is_empty() { "running".to_string() } else { t.waiting.clone() }
            )
        })
        .collect()
}

pub fn call(h: &mut Host, c: &mut Cpu, name: &str) -> bool {
    let (a0, a1, a2) = (c.r[0], c.r[1], c.r[2]);
    if matches!(
        name,
        "pthread_join" | "pthread_mutex_lock" | "pthread_cond_wait" | "pthread_cond_timedwait" | "semaphore_wait" | "usleep"
    ) {
        let me = h.threads.current;
        h.threads.list[me].waiting = format!("{name}({a0:#x}, {a1:#x}) from {:#x}", c.r[14]);
    }
    let r0 = match name {
        "pthread_create" => {
            // (pthread_t *out, attr, start, arg)
            let id = create(h, a2, c.r[3]);
            if a0 != 0 {
                h.wr32(a0, id);
            }
            if id == 0 {
                11 // EAGAIN
            } else {
                0
            }
        }
        "pthread_join" => {
            let v = join(h, a0);
            if a1 != 0 {
                h.wr32(a1, v);
            }
            0
        }
        "pthread_exit" => {
            exit(h, a0);
            0
        }
        "pthread_detach" | "pthread_kill" | "pthread_sigmask" | "pthread_attr_init" | "pthread_attr_destroy"
        | "pthread_attr_setdetachstate" | "pthread_attr_setscope" | "pthread_attr_setstacksize" | "pthread_key_delete" => 0,
        "pthread_attr_getdetachstate" => {
            if a1 != 0 {
                h.wr32(a1, 1); // PTHREAD_CREATE_JOINABLE
            }
            0
        }
        "pthread_getschedparam" => {
            if a1 != 0 {
                h.wr32(a1, 1); // SCHED_OTHER
            }
            if a2 != 0 {
                h.wr32(a2, 31);
            }
            0
        }
        "pthread_equal" => (a0 == a1) as u32,
        "pthread_self" => self_id(h),
        "pthread_key_create" => {
            let k = h.threads.keys;
            h.threads.keys += 1;
            h.wr32(a0, k);
            0
        }
        "pthread_getspecific" => tls_get(h, a0),
        "pthread_setspecific" => {
            tls_set(h, a0, a1);
            0
        }
        "pthread_mutex_lock" => mutex_lock(h, a0, false),
        "pthread_mutex_trylock" => mutex_lock(h, a0, true),
        "pthread_mutex_unlock" => mutex_unlock(h, a0),
        "pthread_mutex_init" | "pthread_mutex_destroy" => {
            h.threads.mutexes.remove(&a0);
            0
        }
        "pthread_mutexattr_gettype" => {
            if a1 != 0 {
                h.wr32(a1, 0);
            }
            0
        }
        "pthread_cond_wait" => cond_wait(h, a0, a1, None),
        "pthread_cond_timedwait" => {
            // Absolute timespec {sec, nsec} on the gettimeofday clock.
            let (sec, nsec) = (h.rd32(a2) as f64, h.rd32(a2 + 4) as f64);
            let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
            let left = (sec + nsec * 1e-9 - wall).max(0.0);
            let d = h.ui.now() + left;
            cond_wait(h, a0, a1, Some(d))
        }
        "pthread_cond_signal" | "pthread_cond_broadcast" => cond_signal(h, a0),
        "pthread_cond_init" | "pthread_cond_destroy" => 0,
        // semaphore_create(task, semaphore_t *out, policy, value)
        "semaphore_create" => {
            let id = sem_create(h, c.r[3] as i32 as i64);
            h.wr32(a1, id);
            0
        }
        "semaphore_signal" => sem_signal(h, a0),
        "semaphore_wait" => sem_wait(h, a0, None),
        // setjmp: the loader marks where the game's exit returns to; the
        // port ends the thread instead (longjmp), so it only returns 0.
        "setjmp" | "_setjmp" => 0,
        "longjmp" | "_longjmp" => {
            h.ui.log.push(format!("longjmp from {:#x}: thread {} ends", c.r[14], h.threads.current + 1));
            exit(h, a1);
            0
        }
        "usleep" => {
            sleep(h, a0 as f64 * 1e-6);
            0
        }
        "sched_yield" => {
            yield_now(h);
            0
        }
        _ => return false,
    };
    let me = h.threads.current;
    h.threads.list[me].waiting.clear();
    c.r[0] = r0;
    true
}

pub const NATIVE: &[&str] = &[
    "pthread_create", "pthread_join", "pthread_exit", "pthread_detach", "pthread_kill", "pthread_sigmask",
    "pthread_attr_init", "pthread_attr_destroy", "pthread_attr_setdetachstate", "pthread_attr_setscope",
    "pthread_attr_setstacksize", "pthread_attr_getdetachstate", "pthread_getschedparam", "pthread_equal",
    "pthread_self", "pthread_key_create", "pthread_key_delete", "pthread_getspecific", "pthread_setspecific",
    "pthread_mutex_lock", "pthread_mutex_trylock", "pthread_mutex_unlock", "pthread_mutex_init",
    "pthread_mutex_destroy", "pthread_mutexattr_gettype", "pthread_cond_wait", "pthread_cond_timedwait",
    "pthread_cond_signal", "pthread_cond_broadcast", "pthread_cond_init", "pthread_cond_destroy",
    "semaphore_create", "semaphore_signal", "semaphore_wait", "usleep", "sched_yield", "setjmp", "_setjmp", "longjmp",
    "_longjmp",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Two fibers take turns: each keeps its own stack and registers.
    #[test]
    fn fibers_take_turns() {
        struct Pair {
            main: *mut c_void,
            other: *mut c_void,
            seen: Vec<u64>,
        }
        unsafe extern "system" fn other(p: *mut c_void) {
            let p = p as *mut Pair;
            let mut x = 1.5f64;
            for i in 1u64.. {
                x *= 2.0;
                (*p).seen.push(i * 10 + x as u64);
                fiber::switch(&mut (*p).other, (*p).main);
            }
        }
        unsafe {
            let mut p = Pair { main: fiber::of_this_thread(), other: std::ptr::null_mut(), seen: Vec::new() };
            let pp: *mut Pair = &mut p;
            (*pp).other = fiber::create(1 << 20, other, pp as *mut c_void);
            assert!(!(*pp).other.is_null());
            let (mut a, mut b) = (3u64, 0.25f64);
            for _ in 0..3 {
                a = a * 7 + 1;
                b += 0.5;
                fiber::switch(&mut (*pp).main, (*pp).other);
            }
            assert_eq!((a, b), (1086, 1.75));
            assert_eq!((*pp).seen, [13, 26, 42]);
        }
    }
}
