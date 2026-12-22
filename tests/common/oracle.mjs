// O lado Node do harness de oráculo (`tests/common/oracle.rs`): chama a função
// do programa e imprime o retorno na última linha, no codec JSON, como fazem
// o `dormant run` e o JavaScript compilado.
import { decode, encode } from "../../runtime/value.js";

export async function runOracle(fn, types, argsJson) {
  const json = JSON.parse(argsJson);
  if (!Array.isArray(json) || json.length !== types.length) {
    throw new TypeError(`esperava uma lista com ${types.length} argumento(s), veio ${argsJson}`);
  }
  const args = json.map((arg, index) => {
    try {
      return decode(arg, types[index]);
    } catch (err) {
      throw new TypeError(`argumento ${index + 1}: ${err.message}`);
    }
  });
  const result = await fn(...args);
  console.log(JSON.stringify(encode(result)));
}
