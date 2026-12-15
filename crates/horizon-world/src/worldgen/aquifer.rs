//! Global fluid selection and the 26.3 aquifer terrain paths.
mod config;
mod noise_based;
use crate::registry::BlockStateId;
pub use config::{AquiferConfig, AquiferField, AquiferSamplers};
pub use noise_based::{
    AquiferBlockStates, AquiferError, NoiseBasedAquifer, RegistryAquiferBlockStates,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidStatus {
    pub level: i32,
    pub state: BlockStateId,
}
impl FluidStatus {
    pub const fn at(self, y: i32, air: BlockStateId) -> BlockStateId {
        if y < self.level { self.state } else { air }
    }
}
pub trait FluidPicker: std::fmt::Debug + Send + Sync {
    fn compute(&self, position: [i32; 3]) -> FluidStatus;
    /// A y above which `top`'s column holds no global fluid up to `top`: there
    /// `compute([x, y, z]).level <= y`, so the terrain fill can skip asking.
    /// `None`, the default, promises nothing, and the fill asks at every block,
    /// as vanilla's `computeSubstance` does.
    fn air_above_y(&self, _top: [i32; 3]) -> Option<i32> {
        None
    }
}
impl<P: FluidPicker + ?Sized> FluidPicker for &P {
    fn compute(&self, position: [i32; 3]) -> FluidStatus {
        P::compute(self, position)
    }
    fn air_above_y(&self, top: [i32; 3]) -> Option<i32> {
        P::air_above_y(self, top)
    }
}
/// State IDs must come from one immutable block registry. Default fluid can be
/// any registered block state; vanilla does not validate its material here.
#[derive(Clone, Copy, Debug)]
pub struct GlobalFluidPicker {
    sea_level: i32,
    default_fluid: BlockStateId,
    lava: BlockStateId,
    /// `(-54).min(sea_level)`, cached at construction: `compute` is called
    /// per non-solid block, so the threshold must not be recomputed there.
    lava_below_y: i32,
}
impl GlobalFluidPicker {
    pub const fn new(
        sea_level: i32,
        default_fluid: BlockStateId,
        lava: BlockStateId,
        // Kept in the signature for existing callers; the disabled-picker
        // branch that returned it had no way to be enabled, so it is not stored.
        _air: BlockStateId,
    ) -> Self {
        Self {
            sea_level,
            default_fluid,
            lava,
            lava_below_y: if sea_level < -54 { sea_level } else { -54 },
        }
    }
}
impl FluidPicker for GlobalFluidPicker {
    fn compute(&self, position: [i32; 3]) -> FluidStatus {
        if position[1] < self.lava_below_y {
            FluidStatus {
                level: -54,
                state: self.lava,
            }
        } else {
            FluidStatus {
                level: self.sea_level,
                state: self.default_fluid,
            }
        }
    }
    /// The level at `top`: the level depends only on y, and no y above the one
    /// at `top` holds fluid (lava below `min(-54, sea level)`, the sea above).
    /// A hook on `compute` that adds fluid above that level replaces this too.
    fn air_above_y(&self, top: [i32; 3]) -> Option<i32> {
        Some(self.compute(top).level)
    }
}
#[derive(Debug)]
pub struct DisabledAquifer<P> {
    picker: P,
    air: BlockStateId,
}
impl<P: FluidPicker> DisabledAquifer<P> {
    pub const fn new(picker: P, air: BlockStateId) -> Self {
        Self { picker, air }
    }
    /// None selects the generator's default solid block. Java DCMPL treats NaN
    /// as -1, so NaN and density <= zero call the picker; density > zero does not.
    pub fn compute_substance(&self, position: [i32; 3], density: f64) -> Option<BlockStateId> {
        if density > 0. {
            None
        } else {
            Some(self.picker.compute(position).at(position[1], self.air))
        }
    }
    pub const fn should_schedule_fluid_update(&self) -> bool {
        false
    }
}
