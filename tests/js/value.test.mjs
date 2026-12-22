// O lado JavaScript do corpus compartilhado de valores. O formato dos vetores
// está em `tests/value_corpus.rs`, que os confere em Rust e também roda este
// arquivo dentro do `cargo test`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { decode, decodeAny, encode, formatLog, formatValue, idiv } from "../../runtime/value.js";

const corpus = JSON.parse(
  readFileSync(new URL("../fixtures/values/corpus.json", import.meta.url), "utf8"),
);

for (const { type, json, canonical, format } of corpus.accepted) {
  test(`aceita ${json} como ${type}`, () => {
    const value = decode(JSON.parse(json), type);
    assert.equal(formatValue(value), format);
    assert.equal(JSON.stringify(encode(value)), canonical ?? json);
  });
}

for (const { json, canonical } of corpus.accepted) {
  test(`aceita ${json} sem saber o tipo`, () => {
    assert.equal(JSON.stringify(encode(decodeAny(JSON.parse(json)))), canonical ?? json);
  });
}

for (const { type, json, error } of corpus.rejected) {
  test(`recusa ${json} como ${type}`, () => {
    assert.throws(() => decode(JSON.parse(json), type), { message: error });
  });
}

for (const { type, json } of corpus.unrepresentable) {
  test(`recusa ${json}, que não descreve um valor`, () => {
    assert.throws(() => decode(JSON.parse(json), type), TypeError);
    assert.throws(() => decodeAny(JSON.parse(json)), TypeError);
  });
}

// Amarra o marcador ao valor: os vetores do corpus comparam só textos.
test("valores especiais têm marcador próprio", () => {
  const cases = [
    [NaN, "NaN"],
    [Infinity, "Infinity"],
    [-Infinity, "-Infinity"],
    [-0, "-0"],
    [undefined, "void"],
  ];
  for (const [value, $dormant] of cases) {
    assert.deepEqual(encode(value), { $dormant });
    const type = value === undefined ? "void" : "float";
    assert.ok(Object.is(decode({ $dormant }, type), value));
  }
});

test("o que não é valor do Dormant não é codificado", () => {
  for (const value of [null, {}, () => 1, 1n, [null], "\ud800"]) {
    assert.throws(() => encode(value), TypeError);
  }
});

test("console.log junta os argumentos com espaço", () => {
  assert.equal(formatLog([]), "");
  assert.equal(formatLog(["total", 1.5, ["a"], -0]), 'total 1.5 ["a"] 0');
});

test("idiv trunca em direção a zero", () => {
  assert.equal(idiv(7, 2), 3);
  assert.equal(idiv(-7, 2), -3);
  assert.equal(idiv(7, -2), -3);
  assert.ok(Object.is(idiv(-1, 2), -0));
});

test("idiv por zero é um erro, e não Infinity", () => {
  assert.throws(() => idiv(1, 0), { name: "RangeError", message: "divisão por zero" });
  assert.throws(() => idiv(0, -0), { message: "divisão por zero" });
});
