import { timingSafeEqual } from "node:crypto";

const MARKER_HEADER = "x-eq-ingress-marker";
const CF_CLIENT_IP_HEADER = "cf-connecting-ip";

function constantTimeEqual(presented: string, expected: string): boolean {
  const a = Buffer.from(presented);
  const b = Buffer.from(expected);
  if (a.length !== b.length) return false;
  return timingSafeEqual(a, b);
}

export function trustedClientIp(request: Request, peer: string, edgeMarker: string | undefined): string {
  if (edgeMarker === undefined || edgeMarker === "") return peer;
  const presented = request.headers.get(MARKER_HEADER);
  if (presented === null || !constantTimeEqual(presented, edgeMarker)) return peer;
  const forwarded = request.headers.get(CF_CLIENT_IP_HEADER)?.trim() ?? "";
  return forwarded === "" ? peer : forwarded;
}
