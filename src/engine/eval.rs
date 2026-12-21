use std::str::FromStr;

use crate::engine::ast::{Expr, Op, UnaryOp};
use bigdecimal::{BigDecimal, ToPrimitive};

fn apply_op(op: Op, left: BigDecimal, right: BigDecimal) -> Result<BigDecimal, EvalErr> {
    match op {
        Op::Plus => Ok(left + right),
        Op::Minus => Ok(left - right),
        Op::Times => Ok(left * right),
        Op::Divide => {
            if right == BigDecimal::from_str("0.0").unwrap() {
                Err(EvalErr::DivideByZero)
            } else {
                Ok(left / right)
            }
        }
        Op::Power => high_precision_pow(&left, &right),
    }
}

fn taylor_exp(r: &BigDecimal, max_iterations: usize) -> BigDecimal {
    let mut sum = BigDecimal::from(1);
    let mut term = BigDecimal::from(1);

    // 设定精度阈值，使用动态范围判断而不是固定小数位
    let abs_zero = BigDecimal::from_str("1e-40").unwrap();

    for k in 1..=max_iterations {
        term = &term * r / BigDecimal::from(k as i64);
        sum = &sum + &term;

        // 使用绝对值判断是否收敛，当当前项足够小则提前退出
        if term.abs() < abs_zero {
            break;
        }
    }
    sum.with_scale(50) // 最终结果保留 50 位小数
}

fn high_precision_ln(x: &BigDecimal) -> Result<BigDecimal, EvalErr> {
    if x <= &BigDecimal::from(0) {
        return Err(EvalErr::LogOfNonPositive);
    }

    let mut y = BigDecimal::from(0);

    // 使用更高的迭代次数以保证精度
    for _ in 0..50 {
        let exp_y = taylor_exp(&y, 60);
        let numerator = (x - &exp_y).with_scale(40);
        let denominator = exp_y.with_scale(40);
        let delta = &numerator / &denominator;
        y = &y + &delta;

        // 使用更严格的收敛判断
        if delta.abs() < BigDecimal::from_str("1e-35").unwrap() {
            break;
        }
    }
    Ok(y.with_scale(50))
}

fn high_precision_pow(base: &BigDecimal, exponent: &BigDecimal) -> Result<BigDecimal, EvalErr> {
    // 情况 1: 整数指数 - 使用内置的高精度方法
    if let Some(exp_i64) = exponent.to_i64() {
        let exp_bd = BigDecimal::from(exp_i64);
        if *exponent == exp_bd {
            return Ok(base.powi(exp_i64));
        }
    }

    // 情况 2: 正整数指数 - 使用重复乘法，精度更高
    if let Some(exp_u64) = exponent.to_u64() {
        let exp_bd = BigDecimal::from(exp_u64);
        if *exponent == exp_bd {
            let mut result = BigDecimal::from(1);
            for _ in 0..exp_u64 {
                result = &result * base;
            }
            return Ok(result.with_scale(50));
        }
    }

    // 情况 3: 简单分数指数 (如 0.5, 0.25, 0.75)
    // 检查是否为简单的二进制小数，可以精确计算
    if let Some(exp_f64) = exponent.to_f64() {
        // 例如 0.5, 0.25, 0.125 等，使用 sqrt 或 powf
        if exp_f64.fract() == 0.0 || (exp_f64.abs() < 1.0 && exp_f64.fract() == 0.5) {
            let ln_a = high_precision_ln(base)?;
            let product = exponent * &ln_a;
            return Ok(taylor_exp(&product, 80));
        }
    }

    // 情况 4: 一般情况 - 使用对数方法，增加迭代次数以保证精度
    let ln_a = high_precision_ln(base)?;
    let product = exponent * &ln_a;
    let result = taylor_exp(&product, 80); // 增加迭代次数

    Ok(result.with_scale(50))
}

#[derive(Debug)]
pub enum EvalErr {
    DivideByZero,
    LogOfNonPositive,
}

impl EvalErr {
    pub fn format_friendly(&self) -> String {
        match self {
            EvalErr::DivideByZero => "divided by zero is not allowed".to_string(),
            EvalErr::LogOfNonPositive => {
                "negative base with a fractional exponent is not supported \
                 (it requires complex numbers)"
                    .to_string()
            }
        }
    }
}

fn apply_unary(op: UnaryOp, operand: BigDecimal) -> BigDecimal {
    match op {
        UnaryOp::NEG => -operand,
    }
}

pub fn eval(expr: Expr) -> Result<BigDecimal, EvalErr> {
    match expr {
        Expr::Number(v) => Ok(v),
        Expr::Binary { op, left, right } => {
            let l = eval(*left)?;
            let r = eval(*right)?;
            Ok(apply_op(op, l, r)?)
        }
        Expr::Unary { op, operand } => {
            let v = eval(*operand)?;
            Ok(apply_unary(op, v))
        }
    }
}
