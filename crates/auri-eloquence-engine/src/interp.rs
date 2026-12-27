//! Translated from `src/delta/delta_rules.c`, `src/port/evv_land.c`, `src/port/evv_arena.c`.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::flags::{
    alu_width, delta_condition, delta_rule_alu, delta_rule_cmp, Flags, A_IMULW, A_SARL, A_SARW, A_SHLL, A_SHLW, CMP_CMPB, CMP_CMPW, CMP_TESTB,
    CMP_TESTW,
};
use crate::lang::{Entry, Language};
use crate::machine::{Jump, JumpKind, Machine, R};
use crate::mem::Ref;
use crate::prim::PrimFn;

const OP_CALL: u8 = 0;
const OP_JUMP: u8 = 1;
const OP_BRANCH: u8 = 2;
const OP_CMP: u8 = 3;
const OP_ALU2: u8 = 4;
const OP_ALU1: u8 = 5;
const OP_LOAD: u8 = 6;
const OP_STORE: u8 = 7;
const OP_SWITCH: u8 = 8;
const OP_MAP: u8 = 9;
const OP_RETURN: u8 = 10;
const OP_SCALE: u8 = 11;
const OP_ADDK: u8 = 12;
const OP_MUL: u8 = 13;
const OP_DIV: u8 = 14;
const OP_WIDEN: u8 = 15;
const OP_SETCC: u8 = 16;
const OP_PUSH: u8 = 17;
const OP_SETARG: u8 = 18;
const OP_POPN: u8 = 19;
const OP_POPREG: u8 = 20;
const OP_FTOL: u8 = 21;
const OP_MULDIV: u8 = 22;

const NARG: usize = 64;
pub const MAXARG: usize = 32;

const K_NONE: u8 = 0;
const K_IMM: u8 = 1;
const K_SYM: u8 = 2;
const K_SLOT: u8 = 3;
const K_SLOTADDR: u8 = 4;
const K_STATE: u8 = 5;
const K_STATEFLD: u8 = 6;
const K_REG: u8 = 7;
const K_IND: u8 = 8;

const M_MOVL: u8 = 0;
const M_MOVB: u8 = 2;
const M_MOVSWL: u8 = 3;
const M_MOVZWL: u8 = 4;
const M_MOVSBL: u8 = 5;
const M_MOVZBL: u8 = 6;

pub(crate) const FRAME_STACK: usize = 4 * 1024 * 1024;
const FRAME_ALIGN: usize = 16;

type PrimTable = Box<[Option<PrimFn>]>;

#[derive(Debug, Default)]
pub struct VmState {
    fs_base: Ref,
    fs_top: Ref,
    fs_end: Ref,
    land: HashSet<Ref>,
    land_live: Vec<Ref>,
    land_outer: bool,
    rule_depth: i32,
    given_up: bool,
    here: Option<(usize, usize)>,
    pub trace: u8,
    pub trace_out: String,
    rule_calls: i64,
    pub steps: u64,
    prims: Vec<Option<PrimTable>>,
}

struct Interp {
    reg: [i32; 8],
    arg: [i32; NARG],
    argn: i32,
    base: Ref,
    state: Ref,
    code: usize,
    pc: i32,
    answer: i32,
    done: bool,
    fl: Flags,
}

fn get16(code: &[u8], p: usize) -> u16 {
    u16::from(code[p]) | (u16::from(code[p + 1]) << 8)
}

fn get16s(code: &[u8], p: usize) -> i32 {
    i32::from(get16(code, p) as i16)
}

fn reg_read(st: &Interp, code: u8) -> i32 {
    let v = st.reg[usize::from(code & 7)];
    match code >> 4 {
        1 => (v as u32 & 0xffff) as i32,
        2 => (v as u32 & 0xff) as i32,
        3 => ((v as u32 >> 8) & 0xff) as i32,
        _ => v,
    }
}

fn reg_write(st: &mut Interp, code: u8, v: i32) {
    let p = &mut st.reg[usize::from(code & 7)];
    let old = *p as u32;
    let v = v as u32;
    *p = match code >> 4 {
        1 => (old & 0xffff_0000) | (v & 0xffff),
        2 => (old & 0xffff_ff00) | (v & 0xff),
        3 => (old & 0xffff_00ff) | ((v & 0xff) << 8),
        _ => v,
    } as i32;
}

fn operand_place(m: &Machine, lang: &Language, li: usize, st: &Interp, pp: &mut usize) -> Ref {
    let code = &lang.rule_code;
    let mut p = *pp;
    let kind = code[p];
    p += 1;
    let mut at = 0;
    match kind {
        K_SLOT => {
            at = st.base.wrapping_add(get16s(code, p));
            p += 2;
        }
        K_STATEFLD => {
            at = st.state.wrapping_add(get16s(code, p));
            p += 2;
        }
        K_IND => {
            let mut q = p;
            let inner = operand_read(m, lang, li, st, &mut q, 4, false);
            at = inner.wrapping_add(get16s(code, q));
            p = q + 2;
        }
        K_IMM | K_SYM | K_SLOTADDR | K_STATE => p += 2,
        K_REG => p += 1,
        _ => {}
    }
    *pp = p;
    at
}

fn operand_read(m: &Machine, lang: &Language, li: usize, st: &Interp, pp: &mut usize, w: u8, sext: bool) -> i32 {
    let code = &lang.rule_code;
    let p = *pp;
    match code[p] {
        K_NONE => {
            *pp = p + 1;
            return 0;
        }
        K_IMM => {
            *pp = p + 3;
            return lang.rule_imm[usize::from(get16(code, p + 1))];
        }
        K_SYM => {
            *pp = p + 3;
            return m.lang.loaded[li].1.sym_ref[usize::from(get16(code, p + 1))];
        }
        K_SLOTADDR => {
            *pp = p + 3;
            return st.base.wrapping_add(get16s(code, p + 1));
        }
        K_STATE => {
            *pp = p + 3;
            return st.state.wrapping_add(get16s(code, p + 1));
        }
        K_REG => {
            *pp = p + 2;
            return reg_read(st, code[p + 1]);
        }
        _ => {}
    }
    let at = operand_place(m, lang, li, st, pp);
    if at == 0 {
        return 0;
    }
    match (w, sext) {
        (1, true) => i32::from(m.mem.i8(at)),
        (1, false) => i32::from(m.mem.u8(at)),
        (2, true) => i32::from(m.mem.i16(at)),
        (2, false) => i32::from(m.mem.u16(at)),
        _ => m.mem.i32(at),
    }
}

fn delta_rule_called(m: &mut Machine, lang: &Arc<Language>, li: usize, which: usize, stack: &[i32; NARG], argn: i32, want: usize) -> R<i32> {
    let mut a = [0i32; MAXARG];
    for (i, slot) in a.iter_mut().enumerate().take(want.min(MAXARG)) {
        let at = argn - 1 - i as i32;
        *slot = if at >= 0 && (at as usize) < NARG { stack[at as usize] } else { 0 };
    }
    if m.vm.trace != 0 {
        let name = &lang.entry_names[which];
        if let Some((hl, hr)) = m.vm.here.filter(|_| name == "backtrack_function") {
            let here = &m.lang.loaded[hl].0.rules[hr].name;
            let _ = writeln!(m.vm.trace_out, "# {here} dispatches");
        }
        if m.vm.trace > 1 {
            let mask = lang.entry_argmask.get(which).copied().unwrap_or(0);
            let _ = write!(m.vm.trace_out, "  {name}(");
            for (j, value) in a.iter().enumerate().take(want.min(MAXARG)) {
                let sep = if j != 0 { ", " } else { "" };
                let mark = if (mask >> j) & 1 != 0 { "@" } else { "" };
                let _ = write!(m.vm.trace_out, "{sep}{mark}{:08x}", *value as u32);
            }
            let _ = writeln!(m.vm.trace_out, ")");
        }
    }
    match &lang.entries[which] {
        Entry::Rule(rule) => {
            let params = (lang.rules[*rule].params.max(0) as usize).min(MAXARG);
            delta_run_rule(m, a[0], *rule, &a[..params])
        }
        Entry::Prim(name) => match prim_of(m, lang, li, which) {
            Some(f) => f(m, &a),
            None => Err(m.fault(format!("not translated: {name}"))),
        },
    }
}

fn prim_of(m: &mut Machine, lang: &Language, li: usize, which: usize) -> Option<PrimFn> {
    if let Some(Some(table)) = m.vm.prims.get(li) {
        return table.get(which).copied().flatten();
    }
    bind_prims(m, lang, li);
    let table = m.vm.prims.get(li)?.as_ref()?;
    table.get(which).copied().flatten()
}

#[cold]
fn bind_prims(m: &mut Machine, lang: &Language, li: usize) {
    if m.vm.prims.len() <= li {
        m.vm.prims.resize_with(li + 1, || None);
    }
    let table = lang
        .entries
        .iter()
        .map(|entry| match entry {
            Entry::Prim(name) => crate::prim::lookup(name),
            Entry::Rule(_) => None,
        })
        .collect();
    m.vm.prims[li] = Some(table);
}

fn step(m: &mut Machine, lang: &Arc<Language>, li: usize, st: &mut Interp) -> R<()> {
    let code = &lang.rule_code;
    let mut p = st.code + st.pc as usize;
    let op = code[p];
    p += 1;

    match op {
        OP_CALL => {
            let which = usize::from(get16(code, p));
            p += 2;
            let n = usize::from(code[p]);
            p += 1;
            let want = i32::from(code[p]);
            p += 1;
            if m.vm.trace != 0 && want != st.argn && want < 255 {
                let _ = writeln!(m.vm.trace_out, "# {}: {} in the area, {} expected", lang.entry_names[which], st.argn, want);
            }
            st.reg[0] = delta_rule_called(m, lang, li, which, &st.arg, st.argn, n)?;
        }

        OP_PUSH => {
            let v = operand_read(m, lang, li, st, &mut p, 4, false);
            if st.argn >= 0 && (st.argn as usize) < NARG {
                st.arg[st.argn as usize] = v;
            }
            st.argn += 1;
        }

        OP_SETARG => {
            let k = i32::from(code[p]);
            p += 1;
            let v = operand_read(m, lang, li, st, &mut p, 4, false);
            let at = st.argn - 1 - k;
            if at >= 0 && (at as usize) < NARG {
                st.arg[at as usize] = v;
            }
        }

        OP_POPN => {
            st.argn -= i32::from(code[p]);
            p += 1;
            if st.argn < 0 {
                st.argn = 0;
            }
        }

        OP_POPREG => {
            let reg = code[p];
            p += 1;
            if st.argn > 0 {
                st.argn -= 1;
                if (st.argn as usize) < NARG {
                    let v = st.arg[st.argn as usize];
                    reg_write(st, reg, v);
                }
            }
        }

        OP_JUMP => {
            st.pc = i32::from(get16(code, p));
            return Ok(());
        }

        OP_BRANCH => {
            let cond = code[p];
            p += 1;
            let to = i32::from(get16(code, p));
            p += 2;
            if delta_condition(&st.fl, cond) {
                st.pc = to;
                return Ok(());
            }
        }

        OP_CMP => {
            let kind = code[p];
            p += 1;
            let w = match kind {
                CMP_TESTB | CMP_CMPB => 1,
                CMP_TESTW | CMP_CMPW => 2,
                _ => 4,
            };
            let a = operand_read(m, lang, li, st, &mut p, w, false);
            let b = operand_read(m, lang, li, st, &mut p, w, false);
            delta_rule_cmp(&mut st.fl, kind, a, b);
        }

        OP_ALU2 | OP_ALU1 => {
            let kind = code[p];
            p += 1;
            let w = alu_width(kind);
            let mut a = 0;
            if op == OP_ALU2 {
                a = operand_read(m, lang, li, st, &mut p, w, false);
            } else if matches!(kind, A_SHLL | A_SHLW | A_SARL | A_SARW) {
                a = 1;
            }
            let q = p;
            let b = operand_read(m, lang, li, st, &mut p, w, false);
            let out = delta_rule_alu(&mut st.fl, kind, a, b);
            if code[q] == K_REG {
                reg_write(st, code[q + 1], out);
            } else {
                let mut w2 = q;
                let place = operand_place(m, lang, li, st, &mut w2);
                if place != 0 {
                    if w == 2 {
                        m.mem.set_u16(place, out as u16);
                    } else {
                        m.mem.set_i32(place, out);
                    }
                }
            }
        }

        OP_LOAD => {
            let kind = code[p];
            p += 1;
            let w = match kind {
                M_MOVL => 4,
                M_MOVB | M_MOVSBL | M_MOVZBL => 1,
                _ => 2,
            };
            let sext = matches!(kind, M_MOVSWL | M_MOVSBL);
            let v = operand_read(m, lang, li, st, &mut p, w, sext);
            let mut reg = code[p];
            p += 1;
            if matches!(kind, M_MOVSWL | M_MOVZWL | M_MOVSBL | M_MOVZBL) {
                reg &= 0x0f;
            }
            reg_write(st, reg, v);
        }

        OP_STORE => {
            let kind = code[p];
            p += 1;
            let w = match kind {
                M_MOVL => 4,
                M_MOVB => 1,
                _ => 2,
            };
            let v = operand_read(m, lang, li, st, &mut p, w, false);
            let at = operand_place(m, lang, li, st, &mut p);
            if at != 0 {
                match w {
                    1 => m.mem.set_u8(at, v as u8),
                    2 => m.mem.set_u16(at, v as u16),
                    _ => m.mem.set_i32(at, v),
                }
            }
        }

        OP_SWITCH => {
            let idx = operand_read(m, lang, li, st, &mut p, 4, false);
            let n = i32::from(get16(code, p));
            p += 2;
            if idx >= 0 && idx < n {
                st.pc = i32::from(get16(code, p + 2 * idx as usize));
                return Ok(());
            }
            p += 2 * n as usize;
        }

        OP_MAP => {
            let table = i32::from(get16(code, p));
            p += 2;
            let idx = operand_read(m, lang, li, st, &mut p, 4, false);
            let reg = code[p];
            p += 1;
            let v = lang.rule_map[table.wrapping_add(idx) as usize];
            reg_write(st, reg & 0x0f, i32::from(v));
        }

        OP_RETURN => {
            st.answer = operand_read(m, lang, li, st, &mut p, 4, false);
            st.done = true;
            return Ok(());
        }

        OP_SCALE => {
            let disp = lang.rule_imm[usize::from(get16(code, p))];
            p += 2;
            let base = operand_read(m, lang, li, st, &mut p, 4, false);
            let index = operand_read(m, lang, li, st, &mut p, 4, false);
            let scale = i32::from(code[p]);
            p += 1;
            let reg = code[p];
            p += 1;
            reg_write(st, reg, disp.wrapping_add(base).wrapping_add(index.wrapping_mul(scale)));
        }

        OP_FTOL => {
            let mut acc: f64 = 0.0;
            let steps = code[p];
            p += 1;
            for _ in 0..steps {
                let what = code[p];
                p += 1;
                match what {
                    0 => acc = f64::from(operand_read(m, lang, li, st, &mut p, 4, true)),
                    1 => acc += f64::from(operand_read(m, lang, li, st, &mut p, 4, true)),
                    2 | 3 => {
                        let lo = lang.rule_imm[usize::from(get16(code, p))] as u32;
                        p += 2;
                        let hi = lang.rule_imm[usize::from(get16(code, p))] as u32;
                        p += 2;
                        let k = f64::from_bits(u64::from(lo) | (u64::from(hi) << 32));
                        if what == 2 {
                            acc *= k;
                        } else {
                            acc += k;
                        }
                    }
                    _ => {}
                }
            }
            let reg = code[p];
            p += 1;
            let v = if acc.is_nan() || acc >= 2_147_483_648.0 || acc < -2_147_483_648.0 { i32::MIN } else { acc as i32 };
            reg_write(st, reg, v);
        }

        OP_MULDIV => {
            let round = code[p] != 0;
            p += 1;
            let a = operand_read(m, lang, li, st, &mut p, 4, true);
            let b = operand_read(m, lang, li, st, &mut p, 4, true);
            let c = operand_read(m, lang, li, st, &mut p, 4, true);
            let reg = code[p];
            p += 1;
            reg_write(st, reg, delta_muldiv(a, b, c, round));
        }

        OP_ADDK => {
            let k = lang.rule_imm[usize::from(get16(code, p))];
            p += 2;
            let v = operand_read(m, lang, li, st, &mut p, 4, false);
            let reg = code[p];
            p += 1;
            reg_write(st, reg, v.wrapping_add(k));
        }

        OP_MUL => {
            let kind = code[p];
            p += 1;
            let w = if kind == A_IMULW { 2 } else { 4 };
            let a = operand_read(m, lang, li, st, &mut p, w, true);
            let b = operand_read(m, lang, li, st, &mut p, w, true);
            let reg = code[p];
            p += 1;
            reg_write(st, reg, a.wrapping_mul(b));
        }

        OP_DIV => {
            p += 1;
            let by = operand_read(m, lang, li, st, &mut p, 4, false);
            if by != 0 {
                let num = (i64::from(st.reg[2]) << 32) | i64::from(st.reg[0] as u32);
                st.reg[0] = num.wrapping_div(i64::from(by)) as i32;
                st.reg[2] = num.wrapping_rem(i64::from(by)) as i32;
            }
        }

        OP_WIDEN => {
            p += 1;
            st.reg[2] = st.reg[0] >> 31;
        }

        OP_SETCC => {
            let cond = code[p];
            p += 1;
            let reg = code[p];
            p += 1;
            let v = i32::from(delta_condition(&st.fl, cond));
            reg_write(st, 0x20 | (reg & 0x0f), v);
        }

        _ => {
            st.answer = 0;
            st.done = true;
            return Ok(());
        }
    }

    st.pc = (p - st.code) as i32;
    Ok(())
}

/// `a * b / c`
pub fn delta_muldiv(a: i32, b: i32, c: i32, round: bool) -> i32 {
    let n = i64::from(a) * i64::from(b);
    let an = n.abs();
    let ad = i64::from(c).abs();
    if ad == 0 {
        return 0;
    }
    let q = if round { (an + ad / 2) / ad } else { an / ad };
    (if (n < 0) != (c < 0) { -q } else { q }) as i32
}

impl Machine {
    fn frame_push(&mut self, n: usize) -> Ref {
        if self.vm.fs_base == 0 {
            let base = self.mem.alloc(FRAME_STACK);
            self.vm.fs_base = base;
            self.vm.fs_top = base;
            self.vm.fs_end = base + FRAME_STACK as i32;
        }
        let n = ((n + FRAME_ALIGN - 1) & !(FRAME_ALIGN - 1)) as i32;
        if self.vm.fs_top + n > self.vm.fs_end {
            return 0;
        }
        let p = self.vm.fs_top;
        self.vm.fs_top += n;
        p
    }

    fn frame_pop(&mut self, p: Ref) {
        if p != 0 {
            self.vm.fs_top = p;
        }
    }

    fn land_place(&mut self, name: Ref) {
        self.vm.land.insert(name);
        self.vm.land_live.push(name);
    }

    fn land_mark(&self) -> usize {
        self.vm.land_live.len()
    }

    fn land_release(&mut self, mark: usize) {
        while self.vm.land_live.len() > mark {
            if let Some(name) = self.vm.land_live.pop() {
                self.vm.land.remove(&name);
            }
        }
    }

    /// `EVV_LAND_JUMP(buf, value)`
    pub fn land_jump(&mut self, name: Ref, value: i32) -> Jump {
        if self.vm.land.contains(&name) {
            return Jump { name, value, kind: JumpKind::Landing };
        }
        if self.vm.land_outer {
            return Jump { name, value, kind: JumpKind::Outermost };
        }
        self.fault(format!("the landing {name:#x} was never planted, and no rule is around it"))
    }

    pub fn delta_run_give_up(&mut self) {
        self.vm.given_up = true;
    }

    pub fn delta_run_abandoned(&mut self) -> bool {
        std::mem::take(&mut self.vm.given_up)
    }

    pub fn evv_frame_done(&mut self) {
        if self.vm.fs_base != 0 {
            self.mem.free(self.vm.fs_base);
            self.vm.fs_base = 0;
            self.vm.fs_top = 0;
            self.vm.fs_end = 0;
        }
        self.vm.land.clear();
        self.vm.land_live.clear();
        self.vm.land_outer = false;
    }
}

fn run_bytecode(m: &mut Machine, lang: &Arc<Language>, li: usize, state: Ref, rule: usize, args: &[i32]) -> R<i32> {
    let r = &lang.rules[rule];
    let frame_max = lang.frame_max.max(0) as usize;
    let frame = m.frame_push(frame_max);
    if frame == 0 {
        return Ok(0);
    }
    m.mem.fill(frame, 0, frame_max);
    let mut st = Interp {
        reg: [0; 8],
        arg: [0; NARG],
        argn: 0,
        base: frame + r.frame,
        state,
        code: r.offset as usize,
        pc: 0,
        answer: 0,
        done: false,
        fl: Flags::default(),
    };
    for (i, value) in args.iter().enumerate().take(r.params.max(0) as usize) {
        m.mem.set_i32(st.base + r.pbase + 4 * i as i32, *value);
    }

    let mut planted: Vec<Ref> = Vec::new();
    let mut depth = 0;
    let mut at = 0;
    let stack_mark = m.mem.stack_mark();
    let frame_top = m.vm.fs_top;
    let rule_depth = m.vm.rule_depth;
    let setjmp = lang.rule_setjmp;
    let code = &lang.rule_code;

    let result = loop {
        if st.done {
            break Ok(st.answer);
        }
        let p = st.code + st.pc as usize;
        if code[p] == OP_CALL && i32::from(get16(code, p + 1)) == setjmp {
            let buf = if st.argn > 0 && (st.argn as usize) <= NARG { st.arg[st.argn as usize - 1] } else { 0 };
            st.pc += 5;
            depth = st.argn;
            at = st.pc;
            m.land_place(buf);
            if !planted.contains(&buf) {
                planted.push(buf);
            }
            st.reg[0] = 0;
            continue;
        }
        match step(m, lang, li, &mut st) {
            Ok(()) => m.vm.steps += 1,
            Err(jump) if jump.kind == JumpKind::Landing && planted.contains(&jump.name) && m.vm.land.contains(&jump.name) => {
                m.mem.stack_release(stack_mark);
                m.vm.fs_top = frame_top;
                m.vm.rule_depth = rule_depth;
                st.argn = depth;
                st.pc = at;
                st.reg[0] = jump.value;
            }
            Err(jump) => break Err(jump),
        }
    };

    m.frame_pop(frame);
    result
}

fn lang_of(m: &Machine, state: Ref) -> Option<usize> {
    if state as u32 >= 0x1008 {
        if let Some(index) = crate::lang::delta_lang_of(m, state) {
            return Some(index);
        }
    }
    m.lang.current.or(if m.lang.loaded.is_empty() { None } else { Some(0) })
}

pub fn delta_run_rule(m: &mut Machine, state: Ref, rule: usize, args: &[i32]) -> R<i32> {
    let Some(li) = lang_of(m, state) else {
        return Err(m.fault("the language whose rule is to run is not loaded"));
    };
    let lang = Arc::clone(&m.lang.loaded[li].0);
    let was_lang = m.lang.current;
    m.lang.current = Some(li);

    if m.vm.trace != 0 {
        let r = &lang.rules[rule];
        let same_object = m.vm.here.is_some_and(|(hl, hr)| m.lang.loaded[hl].0.rules[hr].object == r.object);
        if same_object {
            let _ = writeln!(m.vm.trace_out, "# {}", r.name);
        } else {
            m.vm.rule_calls += 1;
            let _ = write!(m.vm.trace_out, "rule {}: {}(", m.vm.rule_calls, r.name);
            for (j, value) in args.iter().enumerate() {
                let sep = if j != 0 { ", " } else { "" };
                let _ = write!(m.vm.trace_out, "{sep}{:08x}", *value as u32);
            }
            let _ = writeln!(m.vm.trace_out, ")");
        }
    }

    let was = m.vm.here;
    m.vm.here = Some((li, rule));
    let mark = m.land_mark();

    if m.vm.rule_depth == 0 {
        m.vm.land_outer = true;
        m.vm.rule_depth += 1;
        let result = run_bytecode(m, &lang, li, state, rule, args);
        m.vm.land_outer = false;
        m.land_release(mark);
        m.vm.rule_depth = 0;
        m.lang.current = was_lang;
        match result {
            Ok(answer) => {
                m.vm.here = was;
                trace_left(m, &lang, rule, answer);
                Ok(answer)
            }
            Err(jump) if jump.kind == JumpKind::Fault => {
                m.vm.given_up = true;
                m.vm.here = was;
                Err(jump)
            }
            Err(_) => {
                m.vm.given_up = true;
                m.vm.here = was;
                Ok(0)
            }
        }
    } else {
        m.vm.rule_depth += 1;
        let result = run_bytecode(m, &lang, li, state, rule, args);
        m.vm.rule_depth -= 1;
        m.land_release(mark);
        m.lang.current = was_lang;
        match result {
            Ok(answer) => {
                m.vm.here = was;
                trace_left(m, &lang, rule, answer);
                Ok(answer)
            }
            Err(jump) => Err(jump),
        }
    }
}

fn trace_left(m: &mut Machine, lang: &Language, rule: usize, answer: i32) {
    if m.vm.trace != 0 {
        let _ = writeln!(m.vm.trace_out, "# {} left with {:08x}", lang.rules[rule].name, answer as u32);
    }
}

pub fn delta_find_rule(m: &Machine, name: &str) -> Option<usize> {
    let li = lang_of(m, 0)?;
    m.lang.loaded[li].0.rules.iter().position(|rule| rule.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{LangImage, Rule};

    fn machine_with(code: Vec<u8>, imm: Vec<i32>, rules: Vec<Rule>, entries: Vec<Entry>) -> Machine {
        let names = entries
            .iter()
            .enumerate()
            .map(|(i, entry)| match entry {
                Entry::Rule(_) => format!("rule{i}"),
                Entry::Prim(name) => name.clone(),
            })
            .collect();
        let lang = Language {
            tag: "test".into(),
            rule_code: code,
            rule_imm: imm,
            entry_argmask: vec![0; entries.len()],
            entry_names: names,
            entries,
            rules,
            rule_setjmp: 0,
            frame_max: 256,
            ..Language::default()
        };
        let mut m = Machine::new();
        m.lang.loaded.push((Arc::new(lang), LangImage::default()));
        m
    }

    fn rule(name: &str, offset: usize, params: i32) -> Rule {
        Rule { name: name.into(), object: "o".into(), offset: offset as i32, length: 0, frame: 128, pbase: 8, params }
    }

    #[test]
    fn a_rule_adds_its_two_arguments() {
        let code = vec![
            OP_LOAD, M_MOVL, K_SLOT, 8, 0, 0, //
            OP_ALU2, 0, K_SLOT, 12, 0, K_REG, 0, //
            OP_RETURN, K_REG, 0,
        ];
        let mut m = machine_with(code, vec![], vec![rule("add", 0, 2)], vec![]);
        assert_eq!(delta_run_rule(&mut m, 0, 0, &[40, 2]), Ok(42));
        assert_eq!(m.vm.rule_depth, 0);
        assert_eq!(m.vm.fs_top, m.vm.fs_base);
    }

    #[test]
    fn a_branch_follows_the_flags_and_a_store_writes_the_frame() {
        let code = vec![
            OP_CMP, 3, K_IMM, 0, 0, K_SLOT, 8, 0, // 0..8
            OP_BRANCH, 0, 15, 0, // 8..12
            OP_RETURN, K_NONE, // 12..14
            0xff, OP_STORE, M_MOVB, K_IMM, 1, 0, K_SLOT, 0xfc, 0xff, // 15..23
            OP_RETURN, K_SLOT, 0xfc, 0xff,
        ];
        let mut m = machine_with(code, vec![7, 0x109], vec![rule("branch", 0, 1)], vec![]);
        assert_eq!(delta_run_rule(&mut m, 0, 0, &[7]), Ok(9));
        assert_eq!(delta_run_rule(&mut m, 0, 0, &[8]), Ok(0));
    }

    #[test]
    fn a_rule_calls_another_by_its_entry() {
        let mut code = vec![
            OP_PUSH, K_SLOT, 12, 0, //
            OP_PUSH, K_SLOT, 8, 0, //
            OP_CALL, 1, 0, 2, 2, //
            OP_POPN, 2, //
            OP_RETURN, K_REG, 0,
        ];
        code.resize(32, 0xff);
        code.extend_from_slice(&[OP_RETURN, K_SLOT, 12, 0]);
        let entries = vec![Entry::Prim("setjmp3".into()), Entry::Rule(1)];
        let mut m = machine_with(code, vec![], vec![rule("dis", 0, 2), rule("ic", 32, 2)], entries);
        m.vm.trace = 2;
        assert_eq!(delta_run_rule(&mut m, 5, 0, &[5, 77]), Ok(77));
        assert_eq!(
            m.vm.trace_out,
            "rule 1: dis(00000005, 0000004d)\n  rule1(00000005, 0000004d)\n# ic\n\
             # ic left with 0000004d\n# dis left with 0000004d\n"
        );
    }

    #[test]
    fn a_jump_lands_where_the_rule_planted_and_restores_the_argument_area() {
        let code = vec![
            OP_PUSH, K_SLOTADDR, 0xc0, 0xff, // 0..4
            OP_CALL, 0, 0, 1, 1, OP_POPN, 1, // 9..11
            OP_CMP, 0, K_REG, 0, K_REG, 0, OP_BRANCH, 1, 36, 0, OP_PUSH, K_IMM, 0, 0, // 21..25
            OP_PUSH, K_IMM, 0, 0, // 25..29
            OP_CALL, 1, 0, 0, 2, OP_RETURN, K_IMM, OP_RETURN, K_REG, 0, // 36
        ];
        let entries = vec![Entry::Prim("setjmp3".into()), Entry::Prim("deneme_jump".into())];
        let mut m = machine_with(code, vec![3, 99], vec![rule("inis", 0, 1)], entries);
        fn jump(m: &mut Machine, _a: &[i32]) -> R<i32> {
            let name = *m.vm.land_live.last().unwrap();
            Err(m.land_jump(name, 5))
        }
        m.vm.prims = vec![Some(Box::new([None, Some(jump as PrimFn)]))];
        assert_eq!(delta_run_rule(&mut m, 0, 0, &[0]), Ok(5));
        assert!(m.vm.land_live.is_empty());
        assert!(!m.delta_run_abandoned());
        assert!(m.vm.land.is_empty());
        assert_eq!(delta_run_rule(&mut m, 0, 0, &[0]), Ok(5));
        assert!(m.vm.land.is_empty());
    }

    #[test]
    fn an_unplanted_landing_gives_the_whole_run_up() {
        let code = vec![OP_CALL, 1, 0, 0, 0, OP_RETURN, K_IMM, 0, 0];
        let entries = vec![Entry::Prim("setjmp3".into()), Entry::Prim("deneme_jump".into())];
        let mut m = machine_with(code, vec![1], vec![rule("empty", 0, 0)], entries);
        fn jump(m: &mut Machine, _a: &[i32]) -> R<i32> {
            Err(m.land_jump(0x5000, 1))
        }
        m.vm.prims = vec![Some(Box::new([None, Some(jump as PrimFn)]))];
        assert_eq!(delta_run_rule(&mut m, 0, 0, &[]), Ok(0));
        assert!(m.delta_run_abandoned());
        assert_eq!(m.vm.rule_depth, 0);
    }

    #[test]
    fn muldiv_rounds_half_away_from_nought() {
        assert_eq!(delta_muldiv(7, 1, 2, true), 4);
        assert_eq!(delta_muldiv(-7, 1, 2, true), -4);
        assert_eq!(delta_muldiv(7, 1, 2, false), 3);
        assert_eq!(delta_muldiv(-7, 1, 2, false), -3);
        assert_eq!(delta_muldiv(5, 5, 0, true), 0);
        assert_eq!(delta_muldiv(100_000, 100_000, 10_000, true), 1_000_000);
    }
}
