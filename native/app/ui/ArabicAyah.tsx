import { ArabicAyah as EqArabicAyah } from "eq-native";

import type { HostProps } from "./platform";

export type TajweedClass =
  | "h"
  | "s"
  | "l"
  | "n"
  | "p"
  | "m"
  | "o"
  | "q"
  | "c"
  | "f"
  | "w"
  | "i"
  | "a"
  | "u"
  | "d"
  | "b"
  | "g";

export type SegmentKind = TajweedClass | "ornament";

export interface AyahSegment {
  text: string;
  tajweed?: SegmentKind | null;
}

export interface ArabicAyahProps extends HostProps {
  segments: readonly AyahSegment[];
  number?: number | null;
  script?: string;
  font?: string;
  size?: number;
  lineHeight?: number;
  label?: string;
}

export function plainSegments(text: string): AyahSegment[] {
  return [{ text }];
}

export function ornamentSegment(ayah: number): AyahSegment {
  return { text: String(ayah), tajweed: "ornament" };
}

export function ArabicAyah(props: ArabicAyahProps) {
  return (
    <EqArabicAyah
      segments={props.segments.map((segment) => segment.text)}
      classes={props.segments.map((segment) => segment.tajweed ?? "")}
      number={props.number}
      script={props.script}
      font={props.font}
      size={props.size}
      lineHeight={props.lineHeight}
      accessibilityLabel={props.label}
      class={props.class}
      style={props.style}
      testID={props.testID}
    />
  );
}
