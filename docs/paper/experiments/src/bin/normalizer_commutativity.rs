use codegen::cel_to_ir::cel_to_log_expr;
use codegen::normalizer::normalize;
fn same(a: &str, b: &str) {
    let x = normalize(&cel_to_log_expr(a).unwrap().expr);
    let y = normalize(&cel_to_log_expr(b).unwrap().expr);
    println!("{:28} vs {:28} -> normalized equal: {}", a, b, x == y);
}
fn main() {
    same("'a' + s", "s + 'a'");
    same("[1] + xs", "xs + [1]");
    same("b'x' + bs", "bs + b'x'");
    same("x + 1", "1 + x");
    same("x != 0 && 10 / x > 1", "10 / x > 1 && x != 0");
    println!("{:?}", normalize(&cel_to_log_expr("'a' + s").unwrap().expr));
}
