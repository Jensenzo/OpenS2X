# Every process's total processor seconds: "id name seconds", a snapshot the
# desktop guard (scripts/run-desk.sh) takes twice and compares.
Get-Process | ForEach-Object { if ($_.CPU -ne $null) { '{0} {1} {2:F2}' -f $_.Id, $_.ProcessName, $_.CPU } }
