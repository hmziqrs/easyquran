import { aboutCounts } from "#src/routes/(marketing)/about/about-counts.js";
import type { RequestHandler } from "./$types";

export const prerender = true;

export const GET: RequestHandler = () => Response.json(aboutCounts());
