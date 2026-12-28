# Integración de FEMReader como DLL para .NET

Esta guía muestra cómo compilar FEMReader como biblioteca nativa de Windows y llamarla desde .NET con P/Invoke. No es un ensamblado administrado ni un paquete NuGet.

## 1) Qué se implementó

Se añadió soporte `cdylib` y API FFI con estas funciones exportadas:

- `femreader_read_models(input_dir, pretty, delete_cache) -> FemreaderResult`
- `femreader_read_models_with_options(input_dir, pretty, delete_cache, ignore_hidden_directories) -> FemreaderResult`
- `femreader_free_string(ptr)`

`femreader_read_models` se conserva por compatibilidad y usa la configuración predeterminada (sin excluir directorios ocultos). Para activar el filtrado desde la DLL, usa `femreader_read_models_with_options` con `ignore_hidden_directories = 1`.

`FemreaderResult` devuelve:

- `json`: puntero UTF-8 con el resultado en caso de éxito.
- `error`: puntero UTF-8 con el error en caso de fallo.

> Si `json != IntPtr.Zero`, la llamada fue exitosa.  
> Si `error != IntPtr.Zero`, la llamada falló.

## 2) Compilar la DLL

En la raíz del proyecto (solo DLL):

```bash
cargo build --release --lib
```

Para un host .NET x64, compila con el target x64 nativo de Windows (por ejemplo, `x86_64-pc-windows-msvc`) y configura la aplicación .NET también como x64. La DLL y el proceso .NET deben tener la misma arquitectura. El target MSVC requiere las herramientas de compilación de Visual Studio; la máquina que distribuya la DLL puede necesitar el Microsoft Visual C++ Redistributable correspondiente.

Verifica el artefacto generado en Windows:

```powershell
cargo build --release --lib
Test-Path .\target\release\femreader.dll
```

La biblioteca de importación `.dll.lib` es para enlazado nativo, no se necesita para P/Invoke. El workflow de Release adjunta solo `femreader.dll`.

Si además quieres el ejecutable CLI en release:

```bash
cargo build --release --bin femreader
```

Artefactos relevantes en Windows:

- `target\release\femreader.dll`
- `target\release\femreader.dll.lib` (si se genera con MSVC; import library para toolchains nativas)

## Publicación automática en GitHub Releases

El workflow `.github/workflows/release.yml` compila la DLL con Rust estable en `windows-latest` y adjunta `target\release\femreader.dll` a un Release de GitHub.

Para lanzar una versión nueva:

```bash
git add .
git commit -m "Prepare release v1.0.0"
git tag v1.0.0
git push origin main
git push origin v1.0.0
```

Al subir el tag `v1.0.0`, GitHub Actions crea o actualiza el Release correspondiente. Sustituye `v1.0.0` por el nombre de la versión que corresponda y adapta el nombre de la rama si no usas `main`.

## 3) Verificar que el CLI sigue funcionando

La llamada CLI que pediste sigue vigente:

```bash
cargo run -- /ruta/absoluta/a/modelos --pretty
```

También puedes usar:

```bash
cargo run -- /ruta/absoluta/a/modelos --output /ruta/absoluta/salida.json --pretty
```

## 4) Ejemplo de uso desde .NET (P/Invoke)

El ejemplo usa `LPUTF8Str` y `Marshal.PtrToStringUTF8`, disponibles en .NET Core 3.0 y versiones posteriores (.NET 5+ incluido). En .NET Framework hay que proporcionar marshalling UTF-8 explícito. Configura la aplicación para la misma arquitectura de la DLL y coloca `femreader.dll` en una ubicación de búsqueda nativa de .NET (por ejemplo, junto al ejecutable de la aplicación).

```csharp
using System;
using System.Runtime.InteropServices;

internal static class FemReaderNative
{
    [StructLayout(LayoutKind.Sequential)]
    internal struct FemreaderResult
    {
        public IntPtr json;
        public IntPtr error;
    }

    [DllImport("femreader", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern FemreaderResult femreader_read_models(
        [MarshalAs(UnmanagedType.LPUTF8Str)] string inputDir,
        byte pretty,
        byte deleteCache);

    [DllImport("femreader", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern FemreaderResult femreader_read_models_with_options(
        [MarshalAs(UnmanagedType.LPUTF8Str)] string inputDir,
        byte pretty,
        byte deleteCache,
        byte ignoreHiddenDirectories);

    [DllImport("femreader", CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern void femreader_free_string(IntPtr ptr);
}

public static class FemReaderClient
{
    public static string ReadModels(
        string absoluteInputDir,
        bool pretty = true,
        bool deleteCache = false,
        bool ignoreHiddenDirectories = false)
    {
        var result = FemReaderNative.femreader_read_models_with_options(
            absoluteInputDir,
            pretty ? (byte)1 : (byte)0,
            deleteCache ? (byte)1 : (byte)0,
            ignoreHiddenDirectories ? (byte)1 : (byte)0);

        try
        {
            if (result.error != IntPtr.Zero)
            {
                var message = Marshal.PtrToStringUTF8(result.error) ?? "Unknown FEMReader error";
                throw new InvalidOperationException(message);
            }

            if (result.json == IntPtr.Zero)
            {
                throw new InvalidOperationException("FEMReader returned no output.");
            }

            return Marshal.PtrToStringUTF8(result.json)
                   ?? throw new InvalidOperationException("Invalid UTF-8 output from FEMReader.");
        }
        finally
        {
            if (result.json != IntPtr.Zero)
            {
                FemReaderNative.femreader_free_string(result.json);
            }

            if (result.error != IntPtr.Zero)
            {
                FemReaderNative.femreader_free_string(result.error);
            }
        }
    }
}
```

## 5) Dónde ubicar la DLL

Opciones comunes:

1. Junto al `.exe` de tu app .NET.
2. En una carpeta de runtime (`runtimes/win-x64/native/`) si empaquetas como NuGet.

.NET debe poder resolver `femreader.dll` en tiempo de ejecución.

## 6) Flujo recomendado para tu caso

1. Compila FEMReader en `release`.
2. Desde .NET llama `ReadModels(@"C:\Modelos", pretty: true, ignoreHiddenDirectories: true)` para ignorar subdirectorios ocultos.
3. Recibe `json` y deserialízalo en tu modelo C#.
4. Libera siempre memoria con `femreader_free_string`.

## 7) Notas importantes

- `input_dir` debe identificar un directorio existente; se recomienda usar una ruta absoluta.
- `pretty = 1` activa JSON indentado (igual que `--pretty` en CLI).
- `delete_cache = 1` elimina `.femreader-cache` al finalizar.
- `ignore_hidden_directories = 1` excluye del JSON los subdirectorios ocultos y sus contenidos. En Windows se omiten los subdirectorios con atributo Hidden o nombre iniciado por punto; en otros sistemas, los que empiezan por punto. La raíz indicada explícitamente siempre se procesa.
- Un `INCLUDE` de un archivo visible que apunte dentro de un directorio omitido seguirá apareciendo como referencia no resuelta.
- La lógica de lectura es la misma para CLI y DLL (misma tubería interna).
- `femreader_free_string` debe liberar cada puntero no nulo devuelto por `femreader_read_models`; no uses `Marshal.FreeHGlobal` ni otro allocator.
- El workflow adjunta la DLL al Release al publicar un tag `v*`; no adjunta el CLI ni la import library.
