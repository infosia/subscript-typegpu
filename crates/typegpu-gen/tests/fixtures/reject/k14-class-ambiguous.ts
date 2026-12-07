// expected-rule: K14
// expected-message: class `Point` in modules `class-names/first` and `class-names/other`: ambiguous schema import from `reject/k14-class-ambiguous.typegpu`
import { Point as First } from "../class-names/first";
import { Point as Other } from "../class-names/other";
import { Point_STRIDE } from "./k14-class-ambiguous.typegpu";
