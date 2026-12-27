use serde::{Deserialize, Serialize};

/// Independent weights for spectral/luminosity-class populations. Order is not significant.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StellarPopulationWeights {
    // Existing ordinary default population groups.
    pub a_v: f64,
    pub f_v: f64,
    pub g_v: f64,
    pub k_v: f64,
    pub m_v: f64,
    pub a_iv: f64,
    pub f_iv: f64,
    pub g_iv: f64,
    pub k_iv: f64,
    pub m_iv: f64,
    pub k_iii: f64,
    pub m_iii: f64,
    // Newly available groups are initially opt-in; existing prior weights stay unchanged.
    pub o_v: f64,
    pub b_v: f64,
    pub o_iv: f64,
    pub b_iv: f64,
    pub a_iii: f64,
    pub f_iii: f64,
    pub g_iii: f64,
    pub o_i: f64,
    pub b_i: f64,
    pub a_i: f64,
    pub f_i: f64,
    pub g_i: f64,
    pub k_i: f64,
    pub m_i: f64,
    pub o_ii: f64,
    pub b_ii: f64,
    pub a_ii: f64,
    pub f_ii: f64,
    pub g_ii: f64,
    pub k_ii: f64,
    pub m_ii: f64,
    pub o_iii: f64,
    pub b_iii: f64,
}

impl Default for StellarPopulationWeights {
    fn default() -> Self {
        Self {
            a_v: 0.002,
            f_v: 0.018,
            g_v: 0.100,
            k_v: 0.250,
            m_v: 0.600,
            a_iv: 0.0005,
            f_iv: 0.003,
            g_iv: 0.006,
            k_iv: 0.007,
            m_iv: 0.0005,
            k_iii: 0.009,
            m_iii: 0.004,
            o_v: 0.0,
            b_v: 0.0,
            o_iv: 0.0,
            b_iv: 0.0,
            a_iii: 0.0,
            f_iii: 0.0,
            g_iii: 0.0,
            o_i: 0.0,
            b_i: 0.0,
            a_i: 0.0,
            f_i: 0.0,
            g_i: 0.0,
            k_i: 0.0,
            m_i: 0.0,
            o_ii: 0.0,
            b_ii: 0.0,
            a_ii: 0.0,
            f_ii: 0.0,
            g_ii: 0.0,
            k_ii: 0.0,
            m_ii: 0.0,
            o_iii: 0.0,
            b_iii: 0.0,
        }
    }
}

impl StellarPopulationWeights {
    pub(super) const fn as_array(self) -> [f64; 35] {
        [
            self.a_v, self.f_v, self.g_v, self.k_v, self.m_v, self.a_iv, self.f_iv, self.g_iv,
            self.k_iv, self.m_iv, self.k_iii, self.m_iii, self.o_v, self.b_v, self.o_iv, self.b_iv,
            self.a_iii, self.f_iii, self.g_iii, self.o_i, self.b_i, self.a_i, self.f_i, self.g_i,
            self.k_i, self.m_i, self.o_ii, self.b_ii, self.a_ii, self.f_ii, self.g_ii, self.k_ii,
            self.m_ii, self.o_iii, self.b_iii,
        ]
    }

    pub(super) fn from_array(weights: [f64; 35]) -> Self {
        Self {
            a_v: weights[0],
            f_v: weights[1],
            g_v: weights[2],
            k_v: weights[3],
            m_v: weights[4],
            a_iv: weights[5],
            f_iv: weights[6],
            g_iv: weights[7],
            k_iv: weights[8],
            m_iv: weights[9],
            k_iii: weights[10],
            m_iii: weights[11],
            o_v: weights[12],
            b_v: weights[13],
            o_iv: weights[14],
            b_iv: weights[15],
            a_iii: weights[16],
            f_iii: weights[17],
            g_iii: weights[18],
            o_i: weights[19],
            b_i: weights[20],
            a_i: weights[21],
            f_i: weights[22],
            g_i: weights[23],
            k_i: weights[24],
            m_i: weights[25],
            o_ii: weights[26],
            b_ii: weights[27],
            a_ii: weights[28],
            f_ii: weights[29],
            g_ii: weights[30],
            k_ii: weights[31],
            m_ii: weights[32],
            o_iii: weights[33],
            b_iii: weights[34],
        }
    }

    pub fn solar_like() -> Self {
        Self {
            g_v: 1.0,
            ..Self::from_array([0.0; 35])
        }
    }
}

/// Stellar class prior, separate from system-architecture profile weights.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StellarPopulationSettings {
    pub weights: StellarPopulationWeights,
}

impl StellarPopulationSettings {
    pub fn solar_like() -> Self {
        Self {
            weights: StellarPopulationWeights::solar_like(),
        }
    }
}
