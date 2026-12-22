// Uma lista de `int` não serve onde se espera uma de `float`.
function primeira(xs: float[]): float {
  return xs[0];
}

function usar(notas: int[]): float {
  return primeira(notas);
}
