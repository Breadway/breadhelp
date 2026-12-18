import { test } from "node:test";
import assert from "node:assert/strict";
import { cleanFrontendError } from "./frontendErrors.ts";

test("frontend errors keep bounded message and source", () => {
	assert.deepEqual(cleanFrontendError("  boom  ", "app.ts:1"), { message: "boom", source: "app.ts:1" });
	assert.deepEqual(cleanFrontendError(" ", "x"), null);
	const long = cleanFrontendError("x".repeat(2500), "y".repeat(300));
	assert.ok(long);
	assert.equal(long.message.length, 2000);
	assert.equal(long.source?.length, 200);
});
