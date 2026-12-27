//! The primitives the rules of the languages call, by their names.

use crate::machine::{Machine, R};
use crate::mem::Ref;

pub type PrimFn = fn(&mut Machine, &[i32]) -> R<i32>;

/// `i`
#[inline]
fn arg(a: &[i32], i: usize) -> i32 {
    a.get(i).copied().unwrap_or(0)
}

macro_rules! adapt {
    ($name:ident, $f:path, [$($i:literal : $t:ty),*], ()) => {
        #[allow(clippy::unnecessary_cast)]
        fn $name(m: &mut Machine, a: &[i32]) -> R<i32> {
            $f(m $(, arg(a, $i) as $t)*)?;
            Ok(0)
        }
    };
    ($name:ident, $f:path, [$($i:literal : $t:ty),*], $r:ty) => {
        #[allow(clippy::unnecessary_cast)]
        fn $name(m: &mut Machine, a: &[i32]) -> R<i32> {
            let r: $r = $f(m $(, arg(a, $i) as $t)*)?;
            Ok(r as i32)
        }
    };
    ($name:ident, $f:path, [$($i:literal : $t:ty),*], $r:ty, ... $n:literal) => {
        #[allow(clippy::unnecessary_cast)]
        fn $name(m: &mut Machine, a: &[i32]) -> R<i32> {
            let r: $r = $f(m $(, arg(a, $i) as $t)*, a.get($n..).unwrap_or(&[]))?;
            Ok(r as i32)
        }
    };
}

fn p_setjmp3(m: &mut Machine, _a: &[i32]) -> R<i32> {
    Err(m.fault("setjmp3 was called as a primitive; the interpreter plants the landing"))
}

adapt!(p_actd_goto, crate::delta::d06_rules_variables::actd_goto, [0: Ref], i32);
adapt!(
    p_actd_lookup,
    crate::delta::d07_calc_duration::actd_lookup,
    [0: Ref, 1: i16, 2: Ref, 3: Ref],
    i32
);
adapt!(
    p_addStreamArrayPtValC,
    crate::bridge::stmarray::addStreamArrayPtValC,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref],
    i32
);
adapt!(
    p_addStreamArraySsValC,
    crate::bridge::stmarray::addStreamArraySsValC,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref, 4: Ref],
    i32
);
adapt!(p_addfence, crate::delta::d01_stack_values::addfence, [0: Ref, 1: i8], ());
adapt!(p_advanc, crate::delta::d03_spine_scan::advanc, [0: Ref], i32);
adapt!(p_advance_strm, crate::delta::d06_rules_variables::advance_strm, [0: Ref], i32);
adapt!(p_advance_tok, crate::delta::d03_spine_scan::advance_tok, [0: Ref], i32);
adapt!(p_annoCallback, crate::bridge::deltacb::annoCallback, [0: Ref, 1: Ref, 2: Ref], i32);
adapt!(p_backtrack_function, crate::bridge::deltainit2::backtrack_function, [0: Ref, 1: Ref], i32);
adapt!(p_bsclear, crate::delta::d01_stack_values::bsclear, [0: Ref], ());
adapt!(p_bspop_boa, crate::delta::d01_stack_values::bspop_boa, [0: Ref], Ref);
adapt!(p_bspush_boa, crate::delta::d01_stack_values::bspush_boa, [0: Ref], ());
adapt!(p_bspush_ca, crate::delta::d01_stack_values::bspush_ca, [0: Ref, 1: i16], ());
adapt!(p_bspush_ca_boa, crate::delta::d03_spine_scan::bspush_ca_boa, [0: Ref, 1: i16], ());
adapt!(p_bspush_ca_scan, crate::delta::d01_stack_values::bspush_ca_scan, [0: Ref, 1: i16], ());
adapt!(
    p_bspush_ca_scan_boa,
    crate::delta::d03_spine_scan::bspush_ca_scan_boa,
    [0: Ref, 1: i16],
    ()
);
adapt!(p_bspush_nboa, crate::delta::d01_stack_values::bspush_nboa, [0: Ref], ());
adapt!(p_c_assvar, crate::delta::d06_rules_variables::c_assvar, [0: Ref, 1: Ref], ());
adapt!(
    p_calcETI2WPM,
    crate::delta::d06_rules_variables::calcETI2WPM,
    [0: Ref, 1: Ref, 2: Ref],
    i32
);
adapt!(p_calcHZ2ETI, crate::delta::d07_calc_duration::calcHZ2ETI, [0: Ref, 1: Ref, 2: Ref], i32);
adapt!(p_calcHZ2ST, crate::delta::d07_calc_duration::calcHZ2ST, [0: Ref, 1: Ref, 2: Ref], i32);
adapt!(
    p_calcIntoni,
    crate::delta::d06_rules_variables::calcIntoni,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref, 4: Ref],
    i32
);
adapt!(
    p_calcMidline,
    crate::delta::d06_rules_variables::calcMidline,
    [0: Ref, 1: Ref, 2: Ref],
    i32
);
adapt!(p_calcST2HZ, crate::delta::d07_calc_duration::calcST2HZ, [0: Ref, 1: Ref, 2: Ref], i32);
adapt!(
    p_calcSpeedFactori,
    crate::delta::d06_rules_variables::calcSpeedFactori,
    [0: Ref, 1: Ref, 2: Ref],
    i32
);
adapt!(p_calcWPM2ETI, crate::delta::d07_calc_duration::calcWPM2ETI, [0: Ref, 1: Ref, 2: Ref], i32);
adapt!(
    p_callInsertLastDictString,
    crate::bridge::usrdct::callInsertLastDictString,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref],
    i32
);
adapt!(
    p_callSynthesizeArray,
    crate::bridge::klatt_run::callSynthesizeArray,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref, 4: Ref, 5: Ref, 6: Ref, 7: Ref, 8: Ref, 9: Ref, 10: Ref, 11: Ref, 12: Ref, 13: Ref],
    i32, ... 14
);
adapt!(
    p_callUserDictLookup,
    crate::bridge::usrdct::callUserDictLookup,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref],
    i32
);
adapt!(p_chstream, crate::delta::d07_calc_duration::chstream, [0: Ref, 1: i16, 2: u8], i32);
adapt!(p_closeIO, crate::bridge::toeci::closeIO, [0: Ref], i32);
adapt!(p_compare_ptas, crate::delta::d05_delete_insert::compare_ptas, [0: Ref], i32);
adapt!(p_conj_merge, crate::delta::d07_calc_duration::conj_merge, [0: Ref, 1: Ref], i32);
adapt!(p_copyvar, crate::delta::d06_rules_variables::copyvar, [0: Ref, 1: Ref, 2: Ref], ());
adapt!(p_delete_1pt, crate::delta::d05_delete_insert::delete_1pt, [0: Ref, 1: u8], ());
adapt!(p_delete_2pt, crate::delta::d05_delete_insert::delete_2pt, [0: Ref, 1: u8, 2: u8], i32);
adapt!(p_dur_ass, crate::delta::d07_calc_duration::dur_ass, [0: Ref, 1: i8, 2: Ref, 3: u8], i32);
adapt!(
    p_dur_ass61,
    crate::delta::d07_calc_duration::dur_ass61,
    [0: Ref, 1: i8, 2: Ref, 3: u8],
    i32
);
adapt!(p_dur_expr, crate::delta::d07_calc_duration::dur_expr, [0: Ref, 1: u8, 2: Ref], ());
adapt!(p_esprCallback, crate::bridge::deltacb::esprCallback, [0: Ref], i32);
adapt!(
    p_f0_stepi,
    crate::delta::d07_calc_duration::f0_stepi,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref, 4: Ref, 5: Ref],
    i32
);
adapt!(p_fence, crate::delta::d01_stack_values::fence, [0: Ref, 1: i8, 2: Ref], ());
adapt!(p_fixed_exp, crate::delta::fixed::fixed_exp, [0: Ref, 1: i32], i32);
adapt!(p_fixed_exp2, crate::delta::fixed::fixed_exp2, [0: Ref, 1: i32], i32);
adapt!(p_fixed_log, crate::delta::fixed::fixed_log, [0: Ref, 1: i32], i32);
adapt!(p_fixed_pow, crate::delta::fixed::fixed_pow, [0: Ref, 1: i32, 2: i32], i32);
adapt!(
    p_for_adv,
    crate::delta::d06_rules_variables::for_adv,
    [0: Ref, 1: i16, 2: i16, 3: Ref, 4: Ref, 5: Ref],
    i32
);
adapt!(
    p_for_test,
    crate::delta::d06_rules_variables::for_test,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref],
    i32
);
adapt!(
    p_forall_adv_l,
    crate::delta::d06_rules_variables::forall_adv_l,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref],
    i32
);
adapt!(
    p_forall_adv_over_r,
    crate::delta::d07_calc_duration::forall_adv_over_r,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref],
    i32
);
adapt!(
    p_forall_adv_r,
    crate::delta::d06_rules_variables::forall_adv_r,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref],
    i32
);
adapt!(
    p_forall_adv_upto_l,
    crate::delta::d07_calc_duration::forall_adv_upto_l,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref],
    i32
);
adapt!(
    p_forall_adv_upto_r,
    crate::delta::d07_calc_duration::forall_adv_upto_r,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref],
    i32
);
adapt!(
    p_forall_cont_from,
    crate::delta::d03_spine_scan::forall_cont_from,
    [0: Ref, 1: i16, 2: i16, 3: i32, 4: Ref, 5: Ref],
    i32
);
adapt!(
    p_forall_to_test,
    crate::delta::d06_rules_variables::forall_to_test,
    [0: Ref, 1: Ref, 2: Ref],
    i32
);
adapt!(
    p_forto_adv_l,
    crate::delta::d06_rules_variables::forto_adv_l,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref, 6: Ref],
    i32
);
adapt!(
    p_forto_adv_r,
    crate::delta::d04_positions::forto_adv_r,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref, 6: Ref],
    i32
);
adapt!(
    p_forto_adv_upto_l,
    crate::delta::d07_calc_duration::forto_adv_upto_l,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref, 6: Ref],
    i32
);
adapt!(
    p_forto_adv_upto_r,
    crate::delta::d04_positions::forto_adv_upto_r,
    [0: Ref, 1: i16, 2: i16, 3: i16, 4: u8, 5: Ref, 6: Ref],
    i32
);
adapt!(p_get_parm, crate::delta::d03_spine_scan::get_parm, [0: Ref, 1: Ref, 2: Ref, 3: i16], i32);
adapt!(p_if_testeq, crate::delta::d06_rules_variables::if_testeq, [0: Ref], i32);
adapt!(
    p_if_testeq_v_i,
    crate::delta::d06_rules_variables::if_testeq_v_i,
    [0: Ref, 1: Ref, 2: i32],
    i32
);
adapt!(p_if_testge, crate::delta::d06_rules_variables::if_testge, [0: Ref], i32);
adapt!(
    p_if_testge_v_i,
    crate::delta::d06_rules_variables::if_testge_v_i,
    [0: Ref, 1: Ref, 2: i32],
    i32
);
adapt!(p_if_testgt, crate::delta::d06_rules_variables::if_testgt, [0: Ref], i32);
adapt!(
    p_if_testgt_v_i,
    crate::delta::d06_rules_variables::if_testgt_v_i,
    [0: Ref, 1: Ref, 2: i32],
    i32
);
adapt!(p_if_testle, crate::delta::d06_rules_variables::if_testle, [0: Ref], i32);
adapt!(
    p_if_testle_v_i,
    crate::delta::d06_rules_variables::if_testle_v_i,
    [0: Ref, 1: Ref, 2: i32],
    i32
);
adapt!(p_if_testlt, crate::delta::d06_rules_variables::if_testlt, [0: Ref], i32);
adapt!(
    p_if_testlt_v_i,
    crate::delta::d06_rules_variables::if_testlt_v_i,
    [0: Ref, 1: Ref, 2: i32],
    i32
);
adapt!(p_if_testneq, crate::delta::d06_rules_variables::if_testneq, [0: Ref], i32);
adapt!(
    p_if_testneq_v_i,
    crate::delta::d06_rules_variables::if_testneq_v_i,
    [0: Ref, 1: Ref, 2: i32],
    i32
);
adapt!(p_initStreamArrays, crate::bridge::deltainit2::initStreamArrays, [0: Ref], i32);
adapt!(
    p_init_user_dicts,
    crate::bridge::deltainit2::init_user_dicts,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref],
    i32
);
adapt!(p_initdelta, crate::delta::d06_rules_variables::initdelta, [0: Ref, 1: u8, 2: Ref], ());
adapt!(p_initializeIO, crate::bridge::toeci::initializeIO, [0: Ref], i32);
adapt!(
    p_insert_2pt_i,
    crate::delta::d05_delete_insert::insert_2pt_i,
    [0: Ref, 1: u8, 2: u8, 3: Ref, 4: u8],
    i32
);
adapt!(
    p_insert_2pt_s,
    crate::delta::d05_delete_insert::insert_2pt_s,
    [0: Ref, 1: u8, 2: u8, 3: Ref, 4: u8],
    i32
);
adapt!(
    p_insert_2ptv,
    crate::delta::d05_delete_insert::insert_2ptv,
    [0: Ref, 1: u8, 2: Ref, 3: u8],
    i32
);
adapt!(
    p_insert_l,
    crate::delta::d05_delete_insert::insert_l,
    [0: Ref, 1: i8, 2: u8, 3: Ref, 4: u8],
    ()
);
adapt!(p_insert_lv, crate::delta::d07_calc_duration::insert_lv, [0: Ref, 1: u8, 2: Ref, 3: u8], ());
adapt!(
    p_insert_r,
    crate::delta::d05_delete_insert::insert_r,
    [0: Ref, 1: i8, 2: u8, 3: Ref, 4: u8],
    ()
);
adapt!(
    p_insert_rv,
    crate::delta::d05_delete_insert::insert_rv,
    [0: Ref, 1: u8, 2: Ref, 3: u8],
    i32
);
adapt!(p_lpta_ctxtl, crate::delta::d06_rules_variables::lpta_ctxtl, [0: Ref, 1: u8], ());
adapt!(p_lpta_ctxtr, crate::delta::d06_rules_variables::lpta_ctxtr, [0: Ref, 1: u8], ());
adapt!(p_lpta_loadi, crate::delta::d06_rules_variables::lpta_loadi, [0: Ref, 1: u8, 2: i32], ());
adapt!(p_lpta_loadp, crate::delta::d01_stack_values::lpta_loadp, [0: Ref, 1: Ref], ());
adapt!(p_lpta_loadpn, crate::delta::d01_stack_values::lpta_loadpn, [0: Ref, 1: Ref], ());
adapt!(p_lpta_loadv, crate::delta::d06_rules_variables::lpta_loadv, [0: Ref, 1: u8, 2: Ref], ());
adapt!(p_lpta_movel, crate::delta::d04_positions::lpta_movel, [0: Ref, 1: u8], ());
adapt!(p_lpta_mover, crate::delta::d04_positions::lpta_mover, [0: Ref, 1: u8], ());
adapt!(
    p_lpta_rpta_loadp,
    crate::delta::d01_stack_values::lpta_rpta_loadp,
    [0: Ref, 1: Ref, 2: Ref],
    ()
);
adapt!(p_lpta_storep, crate::delta::d05_delete_insert::lpta_storep, [0: Ref, 1: Ref], ());
adapt!(p_lpta_tstctxtl, crate::delta::d07_calc_duration::lpta_tstctxtl, [0: Ref, 1: u8], i32);
adapt!(p_lpta_tstctxtr, crate::delta::d07_calc_duration::lpta_tstctxtr, [0: Ref, 1: u8], i32);
adapt!(p_lpta_tstmovel, crate::delta::d06_rules_variables::lpta_tstmovel, [0: Ref, 1: u8], i32);
adapt!(p_lpta_tstmover, crate::delta::d04_positions::lpta_tstmover, [0: Ref, 1: u8], i32);
adapt!(
    p_mark_i,
    crate::delta::d06_rules_variables::mark_i,
    [0: Ref, 1: u8, 2: u8, 3: i32, 4: u8],
    i32
);
adapt!(
    p_mark_s,
    crate::delta::d05_delete_insert::mark_s,
    [0: Ref, 1: u8, 2: u8, 3: u8, 4: u8],
    i32
);
adapt!(
    p_mark_v,
    crate::delta::d05_delete_insert::mark_v,
    [0: Ref, 1: u8, 2: u8, 3: Ref, 4: u8],
    i32
);
adapt!(p_memcpy, crate::delta::libc::memcpy, [0: Ref, 1: Ref, 2: u32], Ref);
adapt!(p_memset, crate::delta::libc::memset, [0: Ref, 1: i32, 2: u32], Ref);
adapt!(
    p_modulate_pwindi,
    crate::delta::d06_rules_variables::modulate_pwindi,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref],
    i32
);
adapt!(p_modulo, crate::delta::d06_rules_variables::modulo, [0: Ref, 1: Ref, 2: Ref, 3: Ref], i32);
adapt!(p_move_f, crate::delta::d06_rules_variables::move_f, [0: Ref, 1: Ref, 2: i32], ());
adapt!(p_move_i, crate::delta::d06_rules_variables::move_i, [0: Ref, 1: Ref, 2: i16], ());
adapt!(p_ncompare_s, crate::delta::d06_rules_variables::ncompare_s, [0: Ref, 1: u8], ());
adapt!(p_npop, crate::delta::d06_rules_variables::npop, [0: Ref, 1: Ref], ());
adapt!(p_npush_f, crate::delta::d03_spine_scan::npush_f, [0: Ref, 1: i32], ());
adapt!(p_npush_fld, crate::delta::d03_spine_scan::npush_fld, [0: Ref, 1: u8, 2: u8], i32);
adapt!(p_npush_i, crate::delta::d03_spine_scan::npush_i, [0: Ref, 1: i32], ());
adapt!(p_npush_lng, crate::delta::d06_rules_variables::npush_lng, [0: Ref, 1: i32], ());
adapt!(p_npush_s, crate::delta::d03_spine_scan::npush_s, [0: Ref, 1: i32], ());
adapt!(p_npush_v, crate::delta::d06_rules_variables::npush_v, [0: Ref, 1: Ref], ());
adapt!(p_npush_vf, crate::delta::d06_rules_variables::npush_vf, [0: Ref, 1: Ref], ());
adapt!(p_open_input, crate::delta::trace::open_input, [0: Ref, 1: i32], i32);
adapt!(p_open_output, crate::delta::trace::open_output, [0: Ref, 1: i32], i32);
adapt!(p_pause, crate::delta::d06_rules_variables::pause, [0: Ref], ());
adapt!(p_placePhoneme, crate::bridge::deltacb::placePhoneme, [0: Ref, 1: Ref, 2: Ref, 3: Ref], i32);
adapt!(
    p_placePhonemeText,
    crate::bridge::deltacb::placePhonemeText,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref],
    i32
);
adapt!(p_print_lit, crate::delta::trace::print_lit, [0: Ref, 1: i32, 2: Ref], ());
adapt!(
    p_print_stream,
    crate::delta::trace::print_stream,
    [0: Ref, 1: i32, 2: i32, 3: i32, 4: Ref],
    ()
);
adapt!(p_print_var, crate::delta::trace::print_var, [0: Ref, 1: i32, 2: Ref], ());
adapt!(p_proj_def, crate::delta::d06_rules_variables::proj_def, [0: Ref, 1: u8], ());
adapt!(
    p_proj_def_mult,
    crate::delta::d06_rules_variables::proj_def_mult,
    [0: Ref, 1: u8, 2: Ref, 3: Ref],
    ()
);
adapt!(p_proj_l, crate::delta::d07_calc_duration::proj_l, [0: Ref, 1: u8], ());
adapt!(p_proj_r, crate::delta::d07_calc_duration::proj_r, [0: Ref, 1: u8], ());
adapt!(p_push_ptr_init, crate::delta::d03_spine_scan::push_ptr_init, [0: Ref, 1: Ref], ());
adapt!(p_read_tvar, crate::delta::trace::read_tvar, [0: Ref, 1: i8, 2: Ref], i32);
adapt!(p_registerLanguage, crate::bridge::register::registerLanguage, [0: Ref], i32, ... 1);
adapt!(p_registerPhoneme, crate::bridge::register::registerPhoneme, [0: Ref], i32, ... 1);
adapt!(p_registerSAPIVoice, crate::bridge::register::registerSAPIVoice, [0: Ref], i32, ... 1);
adapt!(p_registerVoice, crate::bridge::register::registerVoice, [0: Ref], i32, ... 1);
adapt!(p_remfence, crate::delta::d01_stack_values::remfence, [0: Ref, 1: i8], ());
adapt!(p_resetStreamArrayC, crate::bridge::stmarray::resetStreamArrayC, [0: Ref], i32);
adapt!(p_rpta_ctxtl, crate::delta::d06_rules_variables::rpta_ctxtl, [0: Ref, 1: u8], ());
adapt!(p_rpta_ctxtr, crate::delta::d06_rules_variables::rpta_ctxtr, [0: Ref, 1: u8], ());
adapt!(p_rpta_loadp, crate::delta::d01_stack_values::rpta_loadp, [0: Ref, 1: Ref], ());
adapt!(p_rpta_loadpn, crate::delta::d01_stack_values::rpta_loadpn, [0: Ref, 1: Ref], ());
adapt!(p_rpta_movel, crate::delta::d06_rules_variables::rpta_movel, [0: Ref, 1: u8], ());
adapt!(p_rpta_storep, crate::delta::d06_rules_variables::rpta_storep, [0: Ref, 1: Ref], ());
adapt!(p_savescptr, crate::delta::d03_spine_scan::savescptr, [0: Ref, 1: i16, 2: Ref], ());
adapt!(p_savetok, crate::delta::d06_rules_variables::savetok, [0: Ref, 1: Ref], i32);
adapt!(
    p_setNonSequential,
    crate::bridge::deltainit2::setNonSequential,
    [0: Ref, 1: Ref],
    i32, ... 2
);
adapt!(p_setd_lookup, crate::delta::d04_positions::setd_lookup, [0: Ref, 1: i32, 2: i16], i32);
adapt!(p_setscan_l, crate::delta::d04_positions::setscan_l, [0: Ref, 1: u8], i32);
adapt!(p_setscan_nof_l, crate::delta::d04_positions::setscan_nof_l, [0: Ref, 1: u8], i32);
adapt!(p_setscan_nof_r, crate::delta::d04_positions::setscan_nof_r, [0: Ref, 1: u8], i32);
adapt!(p_setscan_r, crate::delta::d04_positions::setscan_r, [0: Ref, 1: u8], i32);
adapt!(p_settvar_i, crate::delta::d06_rules_variables::settvar_i, [0: Ref, 1: Ref, 2: i32], ());
adapt!(p_settvar_s, crate::delta::d06_rules_variables::settvar_s, [0: Ref, 1: Ref, 2: i32], ());
adapt!(p_startloop, crate::delta::d03_spine_scan::startloop, [0: Ref, 1: i16], ());
adapt!(p_starttest, crate::delta::d01_stack_values::starttest, [0: Ref, 1: i16], ());
adapt!(p_starttest_e, crate::delta::d01_stack_values::starttest_e, [0: Ref, 1: i16], ());
adapt!(p_starttest_l, crate::delta::d01_stack_values::starttest_l, [0: Ref, 1: i16], ());
adapt!(p_succeed, crate::delta::d06_rules_variables::succeed, [0: Ref], i32);
adapt!(p_synthesizingWord, crate::bridge::deltacb::synthesizingWord, [0: Ref, 1: Ref], i32);
adapt!(p_testFldeq, crate::delta::d03_spine_scan::testFldeq, [0: Ref, 1: u8, 2: u8, 3: u8], i32);
adapt!(p_test_ptr, crate::delta::d04_positions::test_ptr, [0: Ref], i32);
adapt!(
    p_test_string_i,
    crate::delta::d03_spine_scan::test_string_i,
    [0: Ref, 1: u8, 2: u8, 3: Ref],
    i32
);
adapt!(
    p_test_string_s,
    crate::delta::d03_spine_scan::test_string_s,
    [0: Ref, 1: u8, 2: u8, 3: Ref],
    i32
);
adapt!(
    p_test_synch,
    crate::delta::d03_spine_scan::test_synch,
    [0: Ref, 1: i16, 2: u8, 3: Ref],
    i32
);
adapt!(p_testeq, crate::delta::d01_stack_values::testeq, [0: Ref], i32);
adapt!(
    p_testeq_tvars,
    crate::delta::d06_rules_variables::testeq_tvars,
    [0: Ref, 1: Ref, 2: Ref],
    i32
);
adapt!(p_testneq, crate::delta::d01_stack_values::testneq, [0: Ref], i32);
adapt!(p_turnLazyWriteOn, crate::bridge::klatt_run::turnLazyWriteOn, [0: Ref], i32);
adapt!(
    p_ventproc,
    crate::delta::d06_rules_variables::ventproc,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref, 4: Ref, 5: Ref],
    i32
);
adapt!(
    p_voiceChangeCallback,
    crate::bridge::deltacb::voiceChangeCallback,
    [0: Ref, 1: Ref, 2: Ref, 3: Ref, 4: Ref, 5: Ref, 6: Ref],
    i32
);
adapt!(p_vretproc, crate::delta::d06_rules_variables::vretproc, [0: Ref, 1: i32], i32);
adapt!(
    p_while_iterate,
    crate::delta::d06_rules_variables::while_iterate,
    [0: Ref, 1: i16, 2: i16],
    i32
);

pub fn lookup(name: &str) -> Option<PrimFn> {
    let f: PrimFn = match name {
        "actd_goto" => p_actd_goto,
        "actd_lookup" => p_actd_lookup,
        "addStreamArrayPtValC" => p_addStreamArrayPtValC,
        "addStreamArraySsValC" => p_addStreamArraySsValC,
        "addfence" => p_addfence,
        "advanc" => p_advanc,
        "advance_strm" => p_advance_strm,
        "advance_tok" => p_advance_tok,
        "annoCallback" => p_annoCallback,
        "backtrack_function" => p_backtrack_function,
        "bsclear" => p_bsclear,
        "bspop_boa" => p_bspop_boa,
        "bspush_boa" => p_bspush_boa,
        "bspush_ca" => p_bspush_ca,
        "bspush_ca_boa" => p_bspush_ca_boa,
        "bspush_ca_scan" => p_bspush_ca_scan,
        "bspush_ca_scan_boa" => p_bspush_ca_scan_boa,
        "bspush_nboa" => p_bspush_nboa,
        "c_assvar" => p_c_assvar,
        "calcETI2WPM" => p_calcETI2WPM,
        "calcHZ2ETI" => p_calcHZ2ETI,
        "calcHZ2ST" => p_calcHZ2ST,
        "calcIntoni" => p_calcIntoni,
        "calcMidline" => p_calcMidline,
        "calcST2HZ" => p_calcST2HZ,
        "calcSpeedFactori" => p_calcSpeedFactori,
        "calcWPM2ETI" => p_calcWPM2ETI,
        "callInsertLastDictString" => p_callInsertLastDictString,
        "callSynthesizeArray" => p_callSynthesizeArray,
        "callUserDictLookup" => p_callUserDictLookup,
        "chstream" => p_chstream,
        "closeIO" => p_closeIO,
        "compare_ptas" => p_compare_ptas,
        "conj_merge" => p_conj_merge,
        "copyvar" => p_copyvar,
        "delete_1pt" => p_delete_1pt,
        "delete_2pt" => p_delete_2pt,
        "dur_ass" => p_dur_ass,
        "dur_ass61" => p_dur_ass61,
        "dur_expr" => p_dur_expr,
        "esprCallback" => p_esprCallback,
        "f0_stepi" => p_f0_stepi,
        "fence" => p_fence,
        "fixed_exp" => p_fixed_exp,
        "fixed_exp2" => p_fixed_exp2,
        "fixed_log" => p_fixed_log,
        "fixed_pow" => p_fixed_pow,
        "for_adv" => p_for_adv,
        "for_test" => p_for_test,
        "forall_adv_l" => p_forall_adv_l,
        "forall_adv_over_r" => p_forall_adv_over_r,
        "forall_adv_r" => p_forall_adv_r,
        "forall_adv_upto_l" => p_forall_adv_upto_l,
        "forall_adv_upto_r" => p_forall_adv_upto_r,
        "forall_cont_from" => p_forall_cont_from,
        "forall_to_test" => p_forall_to_test,
        "forto_adv_l" => p_forto_adv_l,
        "forto_adv_r" => p_forto_adv_r,
        "forto_adv_upto_l" => p_forto_adv_upto_l,
        "forto_adv_upto_r" => p_forto_adv_upto_r,
        "get_parm" => p_get_parm,
        "if_testeq" => p_if_testeq,
        "if_testeq_v_i" => p_if_testeq_v_i,
        "if_testge" => p_if_testge,
        "if_testge_v_i" => p_if_testge_v_i,
        "if_testgt" => p_if_testgt,
        "if_testgt_v_i" => p_if_testgt_v_i,
        "if_testle" => p_if_testle,
        "if_testle_v_i" => p_if_testle_v_i,
        "if_testlt" => p_if_testlt,
        "if_testlt_v_i" => p_if_testlt_v_i,
        "if_testneq" => p_if_testneq,
        "if_testneq_v_i" => p_if_testneq_v_i,
        "initStreamArrays" => p_initStreamArrays,
        "init_user_dicts" => p_init_user_dicts,
        "initdelta" => p_initdelta,
        "initializeIO" => p_initializeIO,
        "insert_2pt_i" => p_insert_2pt_i,
        "insert_2pt_s" => p_insert_2pt_s,
        "insert_2ptv" => p_insert_2ptv,
        "insert_l" => p_insert_l,
        "insert_lv" => p_insert_lv,
        "insert_r" => p_insert_r,
        "insert_rv" => p_insert_rv,
        "lpta_ctxtl" => p_lpta_ctxtl,
        "lpta_ctxtr" => p_lpta_ctxtr,
        "lpta_loadi" => p_lpta_loadi,
        "lpta_loadp" => p_lpta_loadp,
        "lpta_loadpn" => p_lpta_loadpn,
        "lpta_loadv" => p_lpta_loadv,
        "lpta_movel" => p_lpta_movel,
        "lpta_mover" => p_lpta_mover,
        "lpta_rpta_loadp" => p_lpta_rpta_loadp,
        "lpta_storep" => p_lpta_storep,
        "lpta_tstctxtl" => p_lpta_tstctxtl,
        "lpta_tstctxtr" => p_lpta_tstctxtr,
        "lpta_tstmovel" => p_lpta_tstmovel,
        "lpta_tstmover" => p_lpta_tstmover,
        "mark_i" => p_mark_i,
        "mark_s" => p_mark_s,
        "mark_v" => p_mark_v,
        "memcpy" => p_memcpy,
        "memset" => p_memset,
        "modulate_pwindi" => p_modulate_pwindi,
        "modulo" => p_modulo,
        "move_f" => p_move_f,
        "move_i" => p_move_i,
        "ncompare_s" => p_ncompare_s,
        "npop" => p_npop,
        "npush_f" => p_npush_f,
        "npush_fld" => p_npush_fld,
        "npush_i" => p_npush_i,
        "npush_lng" => p_npush_lng,
        "npush_s" => p_npush_s,
        "npush_v" => p_npush_v,
        "npush_vf" => p_npush_vf,
        "open_input" => p_open_input,
        "open_output" => p_open_output,
        "pause" => p_pause,
        "placePhoneme" => p_placePhoneme,
        "placePhonemeText" => p_placePhonemeText,
        "print_lit" => p_print_lit,
        "print_stream" => p_print_stream,
        "print_var" => p_print_var,
        "proj_def" => p_proj_def,
        "proj_def_mult" => p_proj_def_mult,
        "proj_l" => p_proj_l,
        "proj_r" => p_proj_r,
        "push_ptr_init" => p_push_ptr_init,
        "read_tvar" => p_read_tvar,
        "registerLanguage" => p_registerLanguage,
        "registerPhoneme" => p_registerPhoneme,
        "registerSAPIVoice" => p_registerSAPIVoice,
        "registerVoice" => p_registerVoice,
        "remfence" => p_remfence,
        "resetStreamArrayC" => p_resetStreamArrayC,
        "rpta_ctxtl" => p_rpta_ctxtl,
        "rpta_ctxtr" => p_rpta_ctxtr,
        "rpta_loadp" => p_rpta_loadp,
        "rpta_loadpn" => p_rpta_loadpn,
        "rpta_movel" => p_rpta_movel,
        "rpta_storep" => p_rpta_storep,
        "savescptr" => p_savescptr,
        "savetok" => p_savetok,
        "setNonSequential" => p_setNonSequential,
        "setd_lookup" => p_setd_lookup,
        "setjmp3" => p_setjmp3,
        "setscan_l" => p_setscan_l,
        "setscan_nof_l" => p_setscan_nof_l,
        "setscan_nof_r" => p_setscan_nof_r,
        "setscan_r" => p_setscan_r,
        "settvar_i" => p_settvar_i,
        "settvar_s" => p_settvar_s,
        "startloop" => p_startloop,
        "starttest" => p_starttest,
        "starttest_e" => p_starttest_e,
        "starttest_l" => p_starttest_l,
        "succeed" => p_succeed,
        "synthesizingWord" => p_synthesizingWord,
        "testFldeq" => p_testFldeq,
        "test_ptr" => p_test_ptr,
        "test_string_i" => p_test_string_i,
        "test_string_s" => p_test_string_s,
        "test_synch" => p_test_synch,
        "testeq" => p_testeq,
        "testeq_tvars" => p_testeq_tvars,
        "testneq" => p_testneq,
        "turnLazyWriteOn" => p_turnLazyWriteOn,
        "ventproc" => p_ventproc,
        "voiceChangeCallback" => p_voiceChangeCallback,
        "vretproc" => p_vretproc,
        "while_iterate" => p_while_iterate,
        _ => return None,
    };
    Some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: &[&str] = &[
        "actd_goto",
        "actd_lookup",
        "addStreamArrayPtValC",
        "addStreamArraySsValC",
        "addfence",
        "advanc",
        "advance_strm",
        "advance_tok",
        "annoCallback",
        "backtrack_function",
        "bsclear",
        "bspop_boa",
        "bspush_boa",
        "bspush_ca",
        "bspush_ca_boa",
        "bspush_ca_scan",
        "bspush_ca_scan_boa",
        "bspush_nboa",
        "c_assvar",
        "calcETI2WPM",
        "calcHZ2ETI",
        "calcHZ2ST",
        "calcIntoni",
        "calcMidline",
        "calcST2HZ",
        "calcSpeedFactori",
        "calcWPM2ETI",
        "callInsertLastDictString",
        "callSynthesizeArray",
        "callUserDictLookup",
        "chstream",
        "closeIO",
        "compare_ptas",
        "conj_merge",
        "copyvar",
        "delete_1pt",
        "delete_2pt",
        "dur_ass",
        "dur_ass61",
        "dur_expr",
        "esprCallback",
        "f0_stepi",
        "fence",
        "fixed_exp",
        "fixed_exp2",
        "fixed_log",
        "fixed_pow",
        "for_adv",
        "for_test",
        "forall_adv_l",
        "forall_adv_over_r",
        "forall_adv_r",
        "forall_adv_upto_l",
        "forall_adv_upto_r",
        "forall_cont_from",
        "forall_to_test",
        "forto_adv_l",
        "forto_adv_r",
        "forto_adv_upto_l",
        "forto_adv_upto_r",
        "get_parm",
        "if_testeq",
        "if_testeq_v_i",
        "if_testge",
        "if_testge_v_i",
        "if_testgt",
        "if_testgt_v_i",
        "if_testle",
        "if_testle_v_i",
        "if_testlt",
        "if_testlt_v_i",
        "if_testneq",
        "if_testneq_v_i",
        "initStreamArrays",
        "init_user_dicts",
        "initdelta",
        "initializeIO",
        "insert_2pt_i",
        "insert_2pt_s",
        "insert_2ptv",
        "insert_l",
        "insert_lv",
        "insert_r",
        "insert_rv",
        "lpta_ctxtl",
        "lpta_ctxtr",
        "lpta_loadi",
        "lpta_loadp",
        "lpta_loadpn",
        "lpta_loadv",
        "lpta_movel",
        "lpta_mover",
        "lpta_rpta_loadp",
        "lpta_storep",
        "lpta_tstctxtl",
        "lpta_tstctxtr",
        "lpta_tstmovel",
        "lpta_tstmover",
        "mark_i",
        "mark_s",
        "mark_v",
        "memcpy",
        "memset",
        "modulate_pwindi",
        "modulo",
        "move_f",
        "move_i",
        "ncompare_s",
        "npop",
        "npush_f",
        "npush_fld",
        "npush_i",
        "npush_lng",
        "npush_s",
        "npush_v",
        "npush_vf",
        "open_input",
        "open_output",
        "pause",
        "placePhoneme",
        "placePhonemeText",
        "print_lit",
        "print_stream",
        "print_var",
        "proj_def",
        "proj_def_mult",
        "proj_l",
        "proj_r",
        "push_ptr_init",
        "read_tvar",
        "registerLanguage",
        "registerPhoneme",
        "registerSAPIVoice",
        "registerVoice",
        "remfence",
        "resetStreamArrayC",
        "rpta_ctxtl",
        "rpta_ctxtr",
        "rpta_loadp",
        "rpta_loadpn",
        "rpta_movel",
        "rpta_storep",
        "savescptr",
        "savetok",
        "setNonSequential",
        "setd_lookup",
        "setjmp3",
        "setscan_l",
        "setscan_nof_l",
        "setscan_nof_r",
        "setscan_r",
        "settvar_i",
        "settvar_s",
        "startloop",
        "starttest",
        "starttest_e",
        "starttest_l",
        "succeed",
        "synthesizingWord",
        "testFldeq",
        "test_ptr",
        "test_string_i",
        "test_string_s",
        "test_synch",
        "testeq",
        "testeq_tvars",
        "testneq",
        "turnLazyWriteOn",
        "ventproc",
        "voiceChangeCallback",
        "vretproc",
        "while_iterate",
    ];

    #[test]
    fn every_primitive_the_rules_call_is_found() {
        assert_eq!(NAMES.len(), 172);
        for name in NAMES {
            assert!(lookup(name).is_some(), "{name}");
        }
        assert!(lookup("enus_DeltaProc_start").is_none());
    }
}
