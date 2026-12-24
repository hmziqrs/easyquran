import { aboutCounts } from "../about-counts";
import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () => Response.json(aboutCounts());
