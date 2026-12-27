use std::f64::consts::PI;

pub type EasingFn = fn(f64, f64, f64, f64) -> f64;

/// Resolve a TaskbarX easing name (e.g. `"cubiceaseinout"`, `"none"`) to its function.
pub fn resolve_easing(name: &str) -> Option<EasingFn> {
    match name.trim().to_ascii_lowercase().as_str() {
        "none" => None,
        "linear" => Some(linear),
        "expoeaseout" => Some(expo_ease_out),
        "expoeasein" => Some(expo_ease_in),
        "expoeaseinout" => Some(expo_ease_in_out),
        "expoeaseoutin" => Some(expo_ease_out_in),
        "circeaseout" => Some(circ_ease_out),
        "circeasein" => Some(circ_ease_in),
        "circeaseinout" => Some(circ_ease_in_out),
        "circeaseoutin" => Some(circ_ease_out_in),
        "quadeaseout" => Some(quad_ease_out),
        "quadeasein" => Some(quad_ease_in),
        "quadeaseinout" => Some(quad_ease_in_out),
        "quadeaseoutin" => Some(quad_ease_out_in),
        "sineeaseout" => Some(sine_ease_out),
        "sineeasein" => Some(sine_ease_in),
        "sineeaseinout" => Some(sine_ease_in_out),
        "sineeaseoutin" => Some(sine_ease_out_in),
        "cubiceaseout" => Some(cubic_ease_out),
        "cubiceasein" => Some(cubic_ease_in),
        "cubiceaseinout" => Some(cubic_ease_in_out),
        "cubiceaseoutin" => Some(cubic_ease_out_in),
        "quarteaseout" => Some(quart_ease_out),
        "quarteasein" => Some(quart_ease_in),
        "quarteaseinout" => Some(quart_ease_in_out),
        "quarteaseoutin" => Some(quart_ease_out_in),
        "quinteaseout" => Some(quint_ease_out),
        "quinteasein" => Some(quint_ease_in),
        "quinteaseinout" => Some(quint_ease_in_out),
        "quinteaseoutin" => Some(quint_ease_out_in),
        "elasticeaseout" => Some(elastic_ease_out),
        "elasticeasein" => Some(elastic_ease_in),
        "elasticeaseinout" => Some(elastic_ease_in_out),
        "elasticeaseoutin" => Some(elastic_ease_out_in),
        "bounceeaseout" => Some(bounce_ease_out),
        "bounceeasein" => Some(bounce_ease_in),
        "bounceeaseinout" => Some(bounce_ease_in_out),
        "bounceeaseoutin" => Some(bounce_ease_out_in),
        "backeaseout" => Some(back_ease_out),
        "backeasein" => Some(back_ease_in),
        "backeaseinout" => Some(back_ease_in_out),
        "backeaseoutin" => Some(back_ease_out_in),
        _ => Some(cubic_ease_in_out),
    }
}

pub fn linear(t: f64, b: f64, c: f64, d: f64) -> f64 {
    c * t / d + b
}

pub fn expo_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if (t - d).abs() < f64::EPSILON {
        b + c
    } else {
        c * (-(10.0 * t / d).exp2().recip() + 1.0) + b
    }
}

pub fn expo_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t == 0.0 {
        b
    } else {
        c * (10.0 * (t / d - 1.0)).exp2() + b
    }
}

pub fn expo_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t == 0.0 {
        return b;
    }
    if (t - d).abs() < f64::EPSILON {
        return b + c;
    }
    let t2 = t / (d / 2.0);
    if t2 < 1.0 {
        c / 2.0 * (10.0 * (t2 - 1.0)).exp2() + b
    } else {
        c / 2.0 * (-(-10.0 * (t2 - 1.0)).exp2() + 2.0) + b
    }
}

pub fn expo_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        expo_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        expo_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn circ_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d - 1.0;
    c * (1.0 - t * t).max(0.0).sqrt() + b
}

pub fn circ_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d;
    -c * ((1.0 - t * t).max(0.0).sqrt() - 1.0) + b
}

pub fn circ_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let mut t = t / (d / 2.0);
    if t < 1.0 {
        -c / 2.0 * ((1.0 - t * t).max(0.0).sqrt() - 1.0) + b
    } else {
        t -= 2.0;
        c / 2.0 * ((1.0 - t * t).max(0.0).sqrt() + 1.0) + b
    }
}

pub fn circ_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        circ_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        circ_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn quad_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d;
    -c * t * (t - 2.0) + b
}

pub fn quad_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d;
    c * t * t + b
}

pub fn quad_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let mut t = t / (d / 2.0);
    if t < 1.0 {
        c / 2.0 * t * t + b
    } else {
        t -= 1.0;
        -c / 2.0 * (t * (t - 2.0) - 1.0) + b
    }
}

pub fn quad_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        quad_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        quad_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn sine_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    c * (t / d * (PI / 2.0)).sin() + b
}

pub fn sine_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    -c * (t / d * (PI / 2.0)).cos() + c + b
}

pub fn sine_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    -c / 2.0 * ((PI * t / d).cos() - 1.0) + b
}

pub fn sine_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        sine_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        sine_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn cubic_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d - 1.0;
    c * (t * t * t + 1.0) + b
}

pub fn cubic_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d;
    c * t * t * t + b
}

pub fn cubic_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let mut t = t / (d / 2.0);
    if t < 1.0 {
        c / 2.0 * t * t * t + b
    } else {
        t -= 2.0;
        c / 2.0 * (t * t * t + 2.0) + b
    }
}

pub fn cubic_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        cubic_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        cubic_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn quart_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d - 1.0;
    -c * (t * t * t * t - 1.0) + b
}

pub fn quart_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d;
    c * t * t * t * t + b
}

pub fn quart_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let mut t = t / (d / 2.0);
    if t < 1.0 {
        c / 2.0 * t * t * t * t + b
    } else {
        t -= 2.0;
        -c / 2.0 * (t * t * t * t - 2.0) + b
    }
}

pub fn quart_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        quart_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        quart_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn quint_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d - 1.0;
    c * (t * t * t * t * t + 1.0) + b
}

pub fn quint_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = t / d;
    c * t * t * t * t * t + b
}

pub fn quint_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let mut t = t / (d / 2.0);
    if t < 1.0 {
        c / 2.0 * t * t * t * t * t + b
    } else {
        t -= 2.0;
        c / 2.0 * (t * t * t * t * t + 2.0) + b
    }
}

pub fn quint_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        quint_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        quint_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn elastic_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t == 0.0 {
        return b;
    }
    let t = t / d;
    if (t - 1.0).abs() < f64::EPSILON {
        return b + c;
    }
    let p = d * 0.3;
    let s = p / 4.0;
    c * (-10.0 * t).exp2() * ((t * d - s) * (2.0 * PI) / p).sin() + c + b
}

pub fn elastic_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t == 0.0 {
        return b;
    }
    let mut t = t / d;
    if (t - 1.0).abs() < f64::EPSILON {
        return b + c;
    }
    let p = d * 0.3;
    let s = p / 4.0;
    t -= 1.0;
    -(c * (10.0 * t).exp2() * ((t * d - s) * (2.0 * PI) / p).sin()) + b
}

pub fn elastic_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t == 0.0 {
        return b;
    }
    let mut t = t / (d / 2.0);
    if (t - 2.0).abs() < f64::EPSILON {
        return b + c;
    }
    let p = d * (0.3 * 1.5);
    let s = p / 4.0;
    t -= 1.0;
    if t < 0.0 {
        -0.5 * (c * (10.0 * t).exp2() * ((t * d - s) * (2.0 * PI) / p).sin()) + b
    } else {
        c * (-10.0 * t).exp2() * ((t * d - s) * (2.0 * PI) / p).sin() * 0.5 + c + b
    }
}

pub fn elastic_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        elastic_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        elastic_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn bounce_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let mut t = t / d;
    if t < 1.0 / 2.75 {
        c * (7.5625 * t * t) + b
    } else if t < 2.0 / 2.75 {
        t -= 1.5 / 2.75;
        c * (7.5625 * t * t + 0.75) + b
    } else if t < 2.5 / 2.75 {
        t -= 2.25 / 2.75;
        c * (7.5625 * t * t + 0.9375) + b
    } else {
        t -= 2.625 / 2.75;
        c * (7.5625 * t * t + 0.984375) + b
    }
}

pub fn bounce_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    c - bounce_ease_out(d - t, 0.0, c, d) + b
}

pub fn bounce_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        bounce_ease_in(t * 2.0, 0.0, c, d) * 0.5 + b
    } else {
        bounce_ease_out(t * 2.0 - d, 0.0, c, d) * 0.5 + c * 0.5 + b
    }
}

pub fn bounce_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        bounce_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        bounce_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

pub fn back_ease_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let s = 1.70158;
    let t = t / d - 1.0;
    c * (t * t * ((s + 1.0) * t + s) + 1.0) + b
}

pub fn back_ease_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let s = 1.70158;
    let t = t / d;
    c * t * t * ((s + 1.0) * t - s) + b
}

pub fn back_ease_in_out(t: f64, b: f64, c: f64, d: f64) -> f64 {
    let s = 1.70158 * 1.525;
    let mut t = t / (d / 2.0);
    if t < 1.0 {
        c / 2.0 * (t * t * ((s + 1.0) * t - s)) + b
    } else {
        t -= 2.0;
        c / 2.0 * (t * t * ((s + 1.0) * t + s) + 2.0) + b
    }
}

pub fn back_ease_out_in(t: f64, b: f64, c: f64, d: f64) -> f64 {
    if t < d / 2.0 {
        back_ease_out(t * 2.0, b, c / 2.0, d)
    } else {
        back_ease_in((t * 2.0) - d, b + c / 2.0, c / 2.0, d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_37_easings_start_mid_and_end_accurately() {
        let all_names = [
            "linear",
            "expoeaseout",
            "expoeasein",
            "expoeaseinout",
            "expoeaseoutin",
            "circeaseout",
            "circeasein",
            "circeaseinout",
            "circeaseoutin",
            "quadeaseout",
            "quadeasein",
            "quadeaseinout",
            "quadeaseoutin",
            "sineeaseout",
            "sineeasein",
            "sineeaseinout",
            "sineeaseoutin",
            "cubiceaseout",
            "cubiceasein",
            "cubiceaseinout",
            "cubiceaseoutin",
            "quarteaseout",
            "quarteasein",
            "quarteaseinout",
            "quarteaseoutin",
            "quinteaseout",
            "quinteasein",
            "quinteaseinout",
            "quinteaseoutin",
            "elasticeaseout",
            "elasticeasein",
            "elasticeaseinout",
            "elasticeaseoutin",
            "bounceeaseout",
            "bounceeasein",
            "bounceeaseinout",
            "bounceeaseoutin",
            "backeaseout",
            "backeasein",
            "backeaseinout",
            "backeaseoutin",
        ];
        for name in all_names {
            let f = resolve_easing(name).unwrap();
            let start = f(0.0, 10.0, 90.0, 300.0);
            let mid = f(150.0, 10.0, 90.0, 300.0);
            let end = f(300.0, 10.0, 90.0, 300.0);
            assert!(mid.is_finite(), "{name} mid not finite");
            assert!((start - 10.0).abs() < 1e-3, "{name} start={start}");
            assert!((end - 100.0).abs() < 1e-3, "{name} end={end}");
        }
        assert!(resolve_easing("none").is_none());
    }
}
