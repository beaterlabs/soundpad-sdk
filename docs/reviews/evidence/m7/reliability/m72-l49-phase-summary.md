| Run | Rust | Arm | Outcome | Phase | Seen | Median ms | Max ms |
|---|---|---|---|---|---:|---:|---:|
Elapsed from schedule in each arm. Outcome 2 is connect deadline / NotSent; 3 is connect cancelled / NotSent. Blank phases were unobserved. The cancellation clock appears only for the explicit-cancellation arm.
| focused | 1.100.1 | cancel | 3 | scheduled | 100 | 0.000 | 0.000 |
| focused | 1.100.1 | cancel | 3 | first poll | 100 | 0.024 | 0.149 |
| focused | 1.100.1 | cancel | 3 | reserved | 100 | 0.056 | 0.209 |
| focused | 1.100.1 | cancel | 3 | control published | 100 | 0.068 | 0.217 |
| focused | 1.100.1 | cancel | 3 | spawn requested | 100 | 0.068 | 0.217 |
| focused | 1.100.1 | cancel | 3 | owner entered | 100 | 0.170 | 0.536 |
| focused | 1.100.1 | cancel | 3 | pipe configured | 100 | 0.230 | 0.629 |
| focused | 1.100.1 | cancel | 3 | session attached | 100 | 0.258 | 0.653 |
| focused | 1.100.1 | cancel | 3 | barrier send attempted | 100 | 0.258 | 0.653 |
| focused | 1.100.1 | cancel | 3 | barrier received | 100 | 0.269 | 0.805 |
| focused | 1.100.1 | cancel | 3 | explicit cancel issued | 100 | 0.269 | 0.805 |
| focused | 1.100.1 | cancel | 3 | connector returned | 100 | 0.320 | 0.863 |
| focused | 1.100.1 | cancel | 3 | retirement observed | 100 | 0.344 | 0.895 |
| focused | 1.100.1 | cancel | 3 | barrier release | 100 | 0.344 | 0.895 |
| focused | 1.100.1 | cancel | 3 | settled | 100 | 250.721 | 252.572 |
| focused | 1.100.1 | timeout | 2 | scheduled | 100 | 0.000 | 0.000 |
| focused | 1.100.1 | timeout | 2 | first poll | 100 | 0.074 | 0.189 |
| focused | 1.100.1 | timeout | 2 | reserved | 100 | 0.141 | 0.274 |
| focused | 1.100.1 | timeout | 2 | control published | 100 | 0.159 | 0.296 |
| focused | 1.100.1 | timeout | 2 | spawn requested | 100 | 0.159 | 0.297 |
| focused | 1.100.1 | timeout | 2 | owner entered | 100 | 0.306 | 0.601 |
| focused | 1.100.1 | timeout | 2 | pipe configured | 100 | 0.379 | 0.722 |
| focused | 1.100.1 | timeout | 2 | session attached | 100 | 0.410 | 0.754 |
| focused | 1.100.1 | timeout | 2 | barrier send attempted | 100 | 0.410 | 0.754 |
| focused | 1.100.1 | timeout | 2 | barrier received | 100 | 0.438 | 0.788 |
| focused | 1.100.1 | timeout | 2 | deadline observed | 100 | 161.079 | 167.601 |
| focused | 1.100.1 | timeout | 2 | connector returned | 100 | 161.117 | 167.639 |
| focused | 1.100.1 | timeout | 2 | retirement observed | 100 | 161.161 | 167.689 |
| focused | 1.100.1 | timeout | 2 | barrier release | 100 | 161.161 | 167.689 |
| focused | 1.100.1 | timeout | 2 | settled | 100 | 411.598 | 418.141 |

focused 1.100.1 CPU batch counter: 0–0.

| focused | 1.88.0 | cancel | 3 | scheduled | 100 | 0.000 | 0.000 |
| focused | 1.88.0 | cancel | 3 | first poll | 100 | 0.048 | 0.233 |
| focused | 1.88.0 | cancel | 3 | reserved | 100 | 0.076 | 0.272 |
| focused | 1.88.0 | cancel | 3 | control published | 100 | 0.086 | 0.282 |
| focused | 1.88.0 | cancel | 3 | spawn requested | 100 | 0.086 | 0.282 |
| focused | 1.88.0 | cancel | 3 | owner entered | 100 | 0.196 | 0.433 |
| focused | 1.88.0 | cancel | 3 | pipe configured | 100 | 0.251 | 0.520 |
| focused | 1.88.0 | cancel | 3 | session attached | 100 | 0.282 | 0.545 |
| focused | 1.88.0 | cancel | 3 | barrier send attempted | 100 | 0.282 | 0.545 |
| focused | 1.88.0 | cancel | 3 | barrier received | 100 | 0.291 | 0.562 |
| focused | 1.88.0 | cancel | 3 | explicit cancel issued | 100 | 0.291 | 0.562 |
| focused | 1.88.0 | cancel | 3 | connector returned | 100 | 0.356 | 0.632 |
| focused | 1.88.0 | cancel | 3 | retirement observed | 100 | 0.409 | 0.818 |
| focused | 1.88.0 | cancel | 3 | barrier release | 100 | 0.409 | 0.818 |
| focused | 1.88.0 | cancel | 3 | settled | 100 | 250.774 | 251.775 |
| focused | 1.88.0 | timeout | 2 | scheduled | 100 | 0.000 | 0.000 |
| focused | 1.88.0 | timeout | 2 | first poll | 100 | 0.085 | 0.193 |
| focused | 1.88.0 | timeout | 2 | reserved | 100 | 0.176 | 0.328 |
| focused | 1.88.0 | timeout | 2 | control published | 100 | 0.195 | 0.353 |
| focused | 1.88.0 | timeout | 2 | spawn requested | 100 | 0.196 | 0.353 |
| focused | 1.88.0 | timeout | 2 | owner entered | 100 | 0.343 | 0.745 |
| focused | 1.88.0 | timeout | 2 | pipe configured | 100 | 0.413 | 0.833 |
| focused | 1.88.0 | timeout | 2 | session attached | 100 | 0.445 | 0.865 |
| focused | 1.88.0 | timeout | 2 | barrier send attempted | 100 | 0.445 | 0.865 |
| focused | 1.88.0 | timeout | 2 | barrier received | 100 | 0.475 | 0.919 |
| focused | 1.88.0 | timeout | 2 | deadline observed | 100 | 160.157 | 167.799 |
| focused | 1.88.0 | timeout | 2 | connector returned | 100 | 160.214 | 167.842 |
| focused | 1.88.0 | timeout | 2 | retirement observed | 100 | 160.298 | 167.906 |
| focused | 1.88.0 | timeout | 2 | barrier release | 100 | 160.298 | 167.906 |
| focused | 1.88.0 | timeout | 2 | settled | 100 | 410.571 | 418.347 |

focused 1.88.0 CPU batch counter: 0–0.

| pressure | 1.100.1 | cancel | 3 | scheduled | 12 | 0.000 | 0.000 |
| pressure | 1.100.1 | cancel | 3 | first poll | 12 | 0.105 | 0.597 |
| pressure | 1.100.1 | cancel | 3 | reserved | 12 | 0.138 | 0.627 |
| pressure | 1.100.1 | cancel | 3 | control published | 12 | 0.146 | 0.639 |
| pressure | 1.100.1 | cancel | 3 | spawn requested | 12 | 0.146 | 0.639 |
| pressure | 1.100.1 | cancel | 3 | owner entered | 12 | 0.275 | 1.153 |
| pressure | 1.100.1 | cancel | 3 | pipe configured | 12 | 0.331 | 1.222 |
| pressure | 1.100.1 | cancel | 3 | session attached | 12 | 0.357 | 1.253 |
| pressure | 1.100.1 | cancel | 3 | barrier send attempted | 12 | 0.357 | 1.253 |
| pressure | 1.100.1 | cancel | 3 | barrier received | 12 | 0.365 | 1.264 |
| pressure | 1.100.1 | cancel | 3 | explicit cancel issued | 12 | 0.366 | 1.264 |
| pressure | 1.100.1 | cancel | 3 | connector returned | 12 | 0.412 | 1.334 |
| pressure | 1.100.1 | cancel | 3 | retirement observed | 12 | 0.427 | 1.351 |
| pressure | 1.100.1 | cancel | 3 | barrier release | 12 | 0.428 | 1.351 |
| pressure | 1.100.1 | cancel | 3 | settled | 12 | 251.186 | 255.625 |
| pressure | 1.100.1 | timeout | 2 | scheduled | 12 | 0.000 | 0.000 |
| pressure | 1.100.1 | timeout | 2 | first poll | 12 | 0.273 | 1.430 |
| pressure | 1.100.1 | timeout | 2 | reserved | 12 | 0.357 | 1.527 |
| pressure | 1.100.1 | timeout | 2 | control published | 12 | 0.378 | 1.551 |
| pressure | 1.100.1 | timeout | 2 | spawn requested | 12 | 0.378 | 1.551 |
| pressure | 1.100.1 | timeout | 2 | owner entered | 12 | 1.393 | 2.613 |
| pressure | 1.100.1 | timeout | 2 | pipe configured | 12 | 1.481 | 2.695 |
| pressure | 1.100.1 | timeout | 2 | session attached | 12 | 1.522 | 2.737 |
| pressure | 1.100.1 | timeout | 2 | barrier send attempted | 12 | 1.522 | 2.737 |
| pressure | 1.100.1 | timeout | 2 | barrier received | 12 | 1.546 | 2.762 |
| pressure | 1.100.1 | timeout | 2 | deadline observed | 12 | 161.077 | 167.133 |
| pressure | 1.100.1 | timeout | 2 | connector returned | 12 | 161.121 | 167.173 |
| pressure | 1.100.1 | timeout | 2 | retirement observed | 12 | 161.182 | 167.237 |
| pressure | 1.100.1 | timeout | 2 | barrier release | 12 | 161.183 | 167.238 |
| pressure | 1.100.1 | timeout | 2 | settled | 12 | 411.703 | 428.990 |

pressure 1.100.1 CPU batch counter: 142423–168262.

| pressure | 1.88.0 | cancel | 3 | scheduled | 12 | 0.000 | 0.000 |
| pressure | 1.88.0 | cancel | 3 | first poll | 12 | 0.051 | 0.549 |
| pressure | 1.88.0 | cancel | 3 | reserved | 12 | 0.092 | 0.582 |
| pressure | 1.88.0 | cancel | 3 | control published | 12 | 0.103 | 0.592 |
| pressure | 1.88.0 | cancel | 3 | spawn requested | 12 | 0.104 | 0.592 |
| pressure | 1.88.0 | cancel | 3 | owner entered | 12 | 0.242 | 0.730 |
| pressure | 1.88.0 | cancel | 3 | pipe configured | 12 | 0.311 | 0.803 |
| pressure | 1.88.0 | cancel | 3 | session attached | 12 | 0.347 | 0.840 |
| pressure | 1.88.0 | cancel | 3 | barrier send attempted | 12 | 0.347 | 0.840 |
| pressure | 1.88.0 | cancel | 3 | barrier received | 12 | 0.355 | 0.847 |
| pressure | 1.88.0 | cancel | 3 | explicit cancel issued | 12 | 0.356 | 0.847 |
| pressure | 1.88.0 | cancel | 3 | connector returned | 12 | 0.407 | 0.894 |
| pressure | 1.88.0 | cancel | 3 | retirement observed | 12 | 0.455 | 0.932 |
| pressure | 1.88.0 | cancel | 3 | barrier release | 12 | 0.455 | 0.932 |
| pressure | 1.88.0 | cancel | 3 | settled | 12 | 250.873 | 251.460 |
| pressure | 1.88.0 | timeout | 2 | scheduled | 12 | 0.000 | 0.000 |
| pressure | 1.88.0 | timeout | 2 | first poll | 12 | 0.233 | 2.125 |
| pressure | 1.88.0 | timeout | 2 | reserved | 12 | 0.338 | 2.232 |
| pressure | 1.88.0 | timeout | 2 | control published | 12 | 0.362 | 2.256 |
| pressure | 1.88.0 | timeout | 2 | spawn requested | 12 | 0.362 | 2.256 |
| pressure | 1.88.0 | timeout | 2 | owner entered | 12 | 0.653 | 2.447 |
| pressure | 1.88.0 | timeout | 2 | pipe configured | 12 | 1.087 | 3.021 |
| pressure | 1.88.0 | timeout | 2 | session attached | 12 | 1.127 | 3.060 |
| pressure | 1.88.0 | timeout | 2 | barrier send attempted | 12 | 1.127 | 3.060 |
| pressure | 1.88.0 | timeout | 2 | barrier received | 12 | 1.152 | 3.082 |
| pressure | 1.88.0 | timeout | 2 | deadline observed | 12 | 158.901 | 164.898 |
| pressure | 1.88.0 | timeout | 2 | connector returned | 12 | 158.959 | 164.966 |
| pressure | 1.88.0 | timeout | 2 | retirement observed | 12 | 159.050 | 165.059 |
| pressure | 1.88.0 | timeout | 2 | barrier release | 12 | 159.051 | 165.059 |
| pressure | 1.88.0 | timeout | 2 | settled | 12 | 409.530 | 415.332 |

pressure 1.88.0 CPU batch counter: 154553–168762.
