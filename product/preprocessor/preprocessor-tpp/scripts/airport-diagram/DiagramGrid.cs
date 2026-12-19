// SPDX-FileCopyrightText: 2026 Aerobag contributors
// SPDX-License-Identifier: GPL-2.0-only

using System;
using System.Globalization;
using System.IO;
using System.Linq;
using D = ReadArptDgmPng;

// Standalone entry point for the pinned decoder. Export actual printed grid
// intersections in the input raster's frame, not points predicted by its fit.
public static class DiagramGrid {
    public static int Main(string[] args) {
        CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
        try {
            D.Main(new[] { args[0], "-csvoutfile", args[1], "-csvoutid", args[2] });
        } catch (Exception error) when (error.GetType() == typeof(Exception)
            || error is NullReferenceException || error is ArithmeticException
            || error is IndexOutOfRangeException || error is ArgumentException
            || error is FormatException) {
            // Only failures interpreting this drawing can be published as
            // "unverified". Let missing libraries, I/O and runtime errors fail.
            Console.Error.WriteLine(error.Message);
            return 42;
        }

        double dx = D.latLonSlopeX, dy = D.latLonSlopeY;
        double length = Math.Sqrt(dx * dx + dy * dy);
        double cos = dx / length, sin = dy / length;
        // Only OCR clusters have a bounding box. In particular don't pass
        // through an inferred second line on a one-line sheet.
        var printed = D.clusters.Where(c => c.hix > c.lox && c.hiy > c.loy).ToList();
        using (var output = File.AppendText(args[1])) {
            foreach (var lat in printed.Where(c => c.Latitude != 0)) {
                foreach (var lon in printed.Where(c => c.Longitude != 0)) {
                    // The decoder zeroes the unused axis of each grid line.
                    int x = lat.CenterX + lon.CenterX;
                    int y = lat.CenterY + lon.CenterY;
                    if (x == 0 || y == 0) continue;
                    double u = x - D.portWidth / 2.0;
                    double v = y - D.portHeight / 2.0;
                    output.WriteLine("{0:R},{1:R},{2:R},{3:R}", lat.Latitude, lon.Longitude,
                        D.origWidth / 2.0 + cos * u - sin * v,
                        D.origHeight / 2.0 + sin * u + cos * v);
                }
            }
        }
        return 0;
    }
}
