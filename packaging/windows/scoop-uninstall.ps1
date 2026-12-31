$classes = if ($global) { 'HKLM:\Software\Classes' } else { 'HKCU:\Software\Classes' }
$keys = 'Presswork.Typst', 'Applications\presswork.exe', 'presswork', 'Directory\shell\Presswork', 'Directory\Background\shell\Presswork'
foreach ($key in $keys) {
    Remove-Item "$classes\$key" -Recurse -Force -ErrorAction Ignore
}
Remove-ItemProperty "$classes\.typ\OpenWithProgIds" -Name 'Presswork.Typst' -ErrorAction Ignore
