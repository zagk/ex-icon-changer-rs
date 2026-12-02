// ex-icon-changer 아이콘 생성기
// assets/icon.ico (16~256 멀티사이즈) 와 assets/icon.png 를 만든다.
//
// 빌드/실행:
//   csc /out:assets\generate-icon.exe assets\generate-icon.cs
//   assets\generate-icon.exe assets

using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.IO;

internal static class GenerateIcon
{
    private static readonly int[] Sizes = { 16, 24, 32, 48, 64, 128, 256 };

    public static int Main(string[] args)
    {
        string dir = args.Length > 0 ? args[0] : "assets";
        Directory.CreateDirectory(dir);

        string icoPath = Path.Combine(dir, "icon.ico");
        string pngPath = Path.Combine(dir, "icon.png");

        var datas = new byte[Sizes.Length][];
        for (int i = 0; i < Sizes.Length; i++)
        {
            using (Bitmap bmp = Render(Sizes[i]))
            {
                datas[i] = Sizes[i] >= 256 ? PngEntry(bmp) : BmpEntry(bmp);
                if (Sizes[i] == 256) bmp.Save(pngPath, ImageFormat.Png);
            }
        }

        using (var fs = new FileStream(icoPath, FileMode.Create))
        using (var bw = new BinaryWriter(fs))
        {
            bw.Write((ushort)0);              // reserved
            bw.Write((ushort)1);              // type: icon
            bw.Write((ushort)Sizes.Length);   // count

            int offset = 6 + 16 * Sizes.Length;
            for (int i = 0; i < Sizes.Length; i++)
            {
                byte dim = (byte)(Sizes[i] >= 256 ? 0 : Sizes[i]);
                bw.Write(dim);                // width
                bw.Write(dim);                // height
                bw.Write((byte)0);            // colorCount
                bw.Write((byte)0);            // reserved
                bw.Write((ushort)1);          // planes
                bw.Write((ushort)32);         // bitCount
                bw.Write((uint)datas[i].Length);
                bw.Write((uint)offset);
                offset += datas[i].Length;
            }

            foreach (byte[] d in datas) bw.Write(d);
        }

        Console.WriteLine("created: " + icoPath);
        Console.WriteLine("created: " + pngPath);
        return 0;
    }

    private static Bitmap Render(int size)
    {
        var bmp = new Bitmap(size, size, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.Clear(Color.Transparent);

            float pad = Math.Max(0.5f, size * 0.03f);
            var rect = new RectangleF(pad, pad, size - 2 * pad, size - 2 * pad);
            float radius = Math.Max(2f, size * 0.22f);
            float d = radius * 2f;

            using (var path = new GraphicsPath())
            {
                path.AddArc(rect.X, rect.Y, d, d, 180, 90);
                path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
                path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
                path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
                path.CloseFigure();

                using (var brush = new LinearGradientBrush(
                    new PointF(0, 0), new PointF(size, size),
                    Color.FromArgb(255, 255, 77, 141),   // pink
                    Color.FromArgb(255, 166, 77, 255)))  // purple
                {
                    g.FillPath(brush, path);
                }
            }

            // 작은 크기에서는 글자가 뭉개지므로 'e'만, 큰 크기에서는 'ex'
            string text = size >= 32 ? "ex" : "e";
            float emSize = size * (size >= 32 ? 0.52f : 0.62f);

            using (var font = new Font("Segoe UI", emSize, FontStyle.Bold, GraphicsUnit.Pixel))
            using (var fmt = new StringFormat
            {
                Alignment = StringAlignment.Center,
                LineAlignment = StringAlignment.Center,
            })
            using (var white = new SolidBrush(Color.White))
            {
                var textRect = new RectangleF(0, size * -0.02f, size, size);
                g.DrawString(text, font, white, textRect, fmt);
            }
        }
        return bmp;
    }

    /// 32bpp BMP(DIB) 엔트리
    private static byte[] BmpEntry(Bitmap bmp)
    {
        int w = bmp.Width, h = bmp.Height;
        using (var ms = new MemoryStream())
        using (var bw = new BinaryWriter(ms))
        {
            bw.Write((uint)40);              // biSize
            bw.Write(w);                     // biWidth
            bw.Write(h * 2);                 // biHeight (XOR + AND)
            bw.Write((ushort)1);             // biPlanes
            bw.Write((ushort)32);            // biBitCount
            bw.Write((uint)0);               // BI_RGB
            bw.Write((uint)(w * h * 4));     // biSizeImage
            bw.Write(0); bw.Write(0);        // ppm
            bw.Write((uint)0); bw.Write((uint)0);

            // XOR: BGRA, bottom-up
            for (int y = h - 1; y >= 0; y--)
            {
                for (int x = 0; x < w; x++)
                {
                    Color c = bmp.GetPixel(x, y);
                    bw.Write(c.B); bw.Write(c.G); bw.Write(c.R); bw.Write(c.A);
                }
            }

            // AND 마스크: 1bpp, 행 4바이트 정렬, 투명 픽셀 = 1
            int rowBytes = ((w + 31) / 32) * 4;
            var row = new byte[rowBytes];
            for (int y = 0; y < h; y++)
            {
                Array.Clear(row, 0, rowBytes);
                for (int x = 0; x < w; x++)
                {
                    Color c = bmp.GetPixel(x, h - 1 - y);
                    if (c.A == 0)
                        row[x / 8] |= (byte)(0x80 >> (x % 8));
                }
                bw.Write(row);
            }

            bw.Flush();
            return ms.ToArray();
        }
    }

    private static byte[] PngEntry(Bitmap bmp)
    {
        using (var ms = new MemoryStream())
        {
            bmp.Save(ms, ImageFormat.Png);
            return ms.ToArray();
        }
    }
}
