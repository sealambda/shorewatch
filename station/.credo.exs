# Credo (ADR 0060 amendment): the default checks, strict, plus the settings below.
%{
  configs: [
    %{
      name: "default",
      strict: true,
      checks: %{
        extra: [
          # The codebase's ceiling when Credo arrived; the two functions above it
          # carry an inline exception with the reason.
          {Credo.Check.Refactor.CyclomaticComplexity, [max_complexity: 12]},
          # Atoms are never collected: one made from serial or HTTP input could
          # fill the atom table and stop the VM (ADR 0060). Tests may.
          {Credo.Check.Warning.UnsafeToAtom, [files: %{excluded: ["test/"]}]}
        ]
      }
    }
  ]
}
