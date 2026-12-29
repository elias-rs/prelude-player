Add-Type -AssemblyName System.Drawing; $d=$PSScriptRoot; $f=[Drawing.Bitmap]::FromFile("$d\folha.png"); New-Item -ItemType Directory -Force "$d\png" | Out-Null
$p=Get-Content "$d\pos.json" -Raw | ConvertFrom-Json
foreach($n in $p.PSObject.Properties){ $v=$n.Value; $c=$f.Clone((New-Object Drawing.Rectangle $v[0],$v[1],$v[2],$v[2]),'Format32bppArgb'); $c.Save("$d\png\$($n.Name).png",'Png'); $c.Dispose() }
