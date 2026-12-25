//! Named bone and morph indices for the 流萤3.0.pmx rig.
use std::ops::Range;

// Skeleton bones
pub(crate) const CENTER: usize = 2;
pub(crate) const R_FOOT_IK: usize = 6;
pub(crate) const L_FOOT_IK: usize = 9;
pub(crate) const UPPER_BODY: usize = 11;
pub(crate) const CHEST: usize = 12;
pub(crate) const PELVIS: usize = 13;
pub(crate) const NECK: usize = 14;
pub(crate) const HEAD: usize = 15;
pub(crate) const R_SHOULDER: usize = 17;
pub(crate) const R_ARM: usize = 19;
pub(crate) const R_ELBOW: usize = 24;
pub(crate) const R_WRIST: usize = 31;
pub(crate) const L_SHOULDER: usize = 35;
pub(crate) const L_ARM: usize = 37;
pub(crate) const L_ELBOW: usize = 42;
pub(crate) const L_WRIST: usize = 49;
pub(crate) const EYES: usize = 56;
pub(crate) const R_LEG: usize = 58;
pub(crate) const L_LEG: usize = 62;
pub(crate) const R_THIGH: usize = 68;
pub(crate) const R_KNEE: usize = 69;
pub(crate) const L_THIGH: usize = 72;
pub(crate) const L_KNEE: usize = 73;
pub(crate) const R_FINGERS: usize = 86;
pub(crate) const L_FINGERS: usize = 117;
pub(crate) const RIBBON_START: usize = 312;
pub(crate) const RIBBON_END: usize = 340;
pub(crate) const RIBBON_ROOTS: [usize; 2] = [312, 326];
pub(crate) const SLEEVE_CHAINS: [usize; 2] = [554, 562];
pub(crate) const HAIR_HIT: Range<usize> = 214..264;
pub(crate) const SKIRT_HIT: Range<usize> = 588..750;

// Facial morphs
pub(crate) const FIRM_BROW: usize = 0;
pub(crate) const SHY_BROW: usize = 1;
pub(crate) const GENTLE_BROW: usize = 2;
pub(crate) const SURPRISED_BROW: usize = 4;
pub(crate) const BLINK: usize = 6;
pub(crate) const SMILE_EYES: usize = 7;
pub(crate) const SQUEEZE: usize = 14;
pub(crate) const SURPRISED_EYES: usize = 25;
pub(crate) const MOUTH_A: usize = 29;
pub(crate) const MOUTH_I: usize = 31;
pub(crate) const MOUTH_U: usize = 33;
pub(crate) const MOUTH_E: usize = 30;
pub(crate) const MOUTH_O: usize = 34;
pub(crate) const MOUTH_SMILE: usize = 38;
pub(crate) const MOUTH_SOFT: usize = 52;
pub(crate) const BLUSH: usize = 65;
