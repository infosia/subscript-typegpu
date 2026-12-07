// expected-rule: K14
// expected-message: class `Vec4f` in modules `typegpu-types` and `k14-class-registered`: a registered module declares the shared name
@ValueType
class Vec4f { constructor(public x: u32) {} }
