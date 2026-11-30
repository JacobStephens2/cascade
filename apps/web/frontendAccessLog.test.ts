import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The frontend vhost (deploy/cascade.stephens.page.apache.conf) serves the
// /auth sign-in page. Links emailed before the fragment switch carry the
// token in the query string, and Apache's stock `combined` format logs the
// whole request line (%r), query included - so a single-use sign-in token
// would land in the access log. The shipped format must keep the combined
// shape but build the request line from %m %U %H (%U is the path only) and
// leave the Referer out: its URL carries a query string too, and a page
// whose own URL holds a token sends that URL as its subresources' Referer.
//
// Each VirtualHost block is checked on its own because the file's deploy
// notes copy the HTTPS block alone into the certbot -le-ssl.conf file, so
// its format must resolve without anything defined in the other block.

const conf = readFileSync(
  new URL("../../deploy/cascade.stephens.page.apache.conf", import.meta.url),
  "utf8",
);

const vhosts = [...conf.matchAll(/<VirtualHost[\s\S]*?<\/VirtualHost>/g)].map(
  (m) => m[0],
);

function customLogFormat(vhost: string): string {
  const customLogs = [
    ...vhost.matchAll(/^\s*CustomLog\s+\S+\s+(".+?"|\S+)/gm),
  ];
  assert.equal(customLogs.length, 1, "one CustomLog per VirtualHost");
  const target = customLogs[0][1];
  if (target.startsWith('"')) return target.slice(1, -1);
  const defined = vhost.match(
    new RegExp(`^\\s*LogFormat\\s+"((?:[^"\\\\]|\\\\.)*)"\\s+${target}\\s*$`, "m"),
  );
  assert.ok(defined, `CustomLog format "${target}" is defined in the same VirtualHost`);
  return defined[1];
}

function formatDirectives(format: string): string[] {
  return [...format.matchAll(/%[<>!]*([a-zA-Z]|\{[^}]+\}[a-zA-Z]?|%)/g)].map(
    (m) => m[1],
  );
}

test("both frontend VirtualHosts log without the query string", () => {
  assert.equal(vhosts.length, 2, "HTTP and HTTPS VirtualHosts");
  for (const vhost of vhosts) {
    const format = customLogFormat(vhost);
    const directives = formatDirectives(format);
    assert.ok(
      !directives.includes("{Referer}i"),
      "must not log %{Referer}i verbatim: a Referer URL carries its query string",
    );
    assert.ok(directives.includes("U"), "logs the path (%U)");
    assert.ok(directives.includes("m"), "keeps the method (%m)");
    assert.ok(directives.includes("H"), "keeps the protocol (%H)");
    assert.ok(directives.includes("s"), "keeps the status (%s)");
    for (const forbidden of ["r", "q"]) {
      assert.ok(
        !directives.includes(forbidden),
        `must not use %${forbidden}, which carries the query string`,
      );
    }
    for (const directive of directives) {
      assert.doesNotMatch(
        directive,
        /REQUEST_URI|QUERY_STRING|THE_REQUEST/,
        "must not log a variable that carries the query string",
      );
    }
  }
});
